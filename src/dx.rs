// SPDX-License-Identifier: Apache-2.0
// Modified for Shunying since the 0.3.9 reference. See docs/lineage.json and NOTICE.txt.
//! Reuse the DXGI device, duplication and readback texture between hotkeys.
//! No background recording loop: acquire exactly when the user asks for a new frame.
use std::collections::HashMap;
use std::sync::{Arc, Condvar, LazyLock, Mutex};

use crate::{
    desktop::Screen,
    scene::{Area, Scene},
};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromPoint};
use windows::Win32::UI::WindowsAndMessaging::{CURSOR_SHOWING, CURSORINFO, GetCursorInfo};
use windows::Win32::{
    Devices::Display::*,
    Foundation::{ERROR_SUCCESS, HMODULE},
    Graphics::{
        Direct3D::D3D_DRIVER_TYPE_UNKNOWN,
        Direct3D11::*,
        Dxgi::{Common::*, *},
    },
};
use windows::core::{Interface, Result};

fn cursor_on_display(id: u32) -> bool {
    let mut info = CURSORINFO {
        cbSize: std::mem::size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        GetCursorInfo(&mut info).is_ok()
            && info.flags == CURSOR_SHOWING
            && MonitorFromPoint(info.ptScreenPos, MONITOR_DEFAULTTONULL).0 as u32 == id
    }
}

use windows::Win32::System::Com::{CO_MTA_USAGE_COOKIE, CoDecrementMTAUsage, CoIncrementMTAUsage};

/// Keep the Windows capture runtime alive between short-lived monitor workers.
/// Otherwise a pending FrameArrived callback can outlive GraphicsCapture.dll.
pub struct CaptureRuntime(CO_MTA_USAGE_COOKIE);

impl CaptureRuntime {
    pub fn start() -> Result<Self> {
        unsafe { CoIncrementMTAUsage().map(Self) }
    }
}

impl Drop for CaptureRuntime {
    fn drop(&mut self) {
        // SAFETY: this is the cookie from the sole matching increment.
        unsafe {
            let _ = CoDecrementMTAUsage(self.0);
        }
    }
}

static SESSIONS: LazyLock<Mutex<HashMap<u32, Session>>> = LazyLock::new(Default::default);

pub fn prepare(id: u32) {
    std::thread::spawn(move || {
        if let Ok(Some(dev)) = Session::open(id, true) {
            SESSIONS.lock().unwrap().entry(id).or_insert(dev);
        }
    });
}
pub fn capture(screen: Screen, cursor: bool, area: Area) -> Option<Scene> {
    let id = screen.id;
    // Hold the lock only to transfer ownership, so separate monitors can run concurrently.
    let cached = SESSIONS.lock().unwrap().remove(&id);
    let mut session = cached.or_else(|| Session::open(id, cursor).ok().flatten())?;
    // Dropping an invalid session also releases its duplication before a new session retries.
    let image = session.capture(screen, cursor, area).ok()??;
    SESSIONS.lock().unwrap().insert(id, session);
    Some(image)
}

struct Session {
    screen: IDXGIOutput6,
    output: Option<IDXGIOutputDuplication>,
    context: ID3D11DeviceContext,
    device: ID3D11Device,
    staging: Option<ID3D11Texture2D>,
    white: Option<DISPLAYCONFIG_SDR_WHITE_LEVEL>,
    hardware_pointer: bool,
}

impl Session {
    fn open(id: u32, cursor: bool) -> Result<Option<Self>> {
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
            for i in 0.. {
                let Ok(adapter) = factory.EnumAdapters1(i) else {
                    break;
                };
                for j in 0.. {
                    let Ok(output) = adapter.EnumOutputs(j) else {
                        break;
                    };
                    let desc = output.GetDesc()?;
                    if desc.Monitor.0 as u32 != id || !desc.AttachedToDesktop.as_bool() {
                        continue;
                    }
                    let output: IDXGIOutput6 = output.cast()?;
                    let color = output.GetDesc1()?.ColorSpace;
                    let hdr = matches!(
                        color,
                        DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020
                            | DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709
                    );
                    if !cursor && desc.Rotation != DXGI_MODE_ROTATION_IDENTITY {
                        return Ok(None);
                    }
                    let white = if hdr {
                        let Some(request) = white_request(&desc.DeviceName) else {
                            return Ok(None);
                        };
                        Some(request)
                    } else {
                        None
                    };
                    let mut device = None;
                    let adapter: IDXGIAdapter = adapter.cast()?;
                    D3D11CreateDevice(
                        &adapter,
                        D3D_DRIVER_TYPE_UNKNOWN,
                        HMODULE::default(),
                        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                        None,
                        D3D11_SDK_VERSION,
                        Some(&mut device),
                        None,
                        None,
                    )?;
                    let Some(device) = device else {
                        return Ok(None);
                    };
                    let context = device.GetImmediateContext()?;
                    return Ok(Some(Self {
                        screen: output,
                        output: None,
                        context,
                        device,
                        staging: None,
                        white,
                        hardware_pointer: false,
                    }));
                }
            }
        }
        Ok(None)
    }

    fn capture(&mut self, screen: Screen, cursor: bool, area: Area) -> Result<Option<Scene>> {
        let id = screen.id;
        let scale = if let Some(white) = &mut self.white {
            // The SDR white setting can change between captures.
            let status = unsafe { DisplayConfigGetDeviceInfo(&mut white.header) };
            if status != 0 || white.SDRWhiteLevel == 0 {
                return Ok(None);
            }
            1000.0 / white.SDRWhiteLevel as f32
        } else {
            1.0
        };
        let first_frame = self.output.is_none() && !cursor;
        let desc = if cursor || self.white.is_none() {
            self.capture_with_system_cursor(cursor)?
        } else {
            self.duplicate_without_cursor(id)?
        };
        let Some(desc) = desc else { return Ok(None) };
        let image = self.read_staging(desc, scale, screen, area)?;
        // Some drivers initially return an empty duplication texture. Retry once
        // only for an entirely black first frame, never for a normal desktop.
        if first_frame
            && image
                .as_ref()
                .is_some_and(|i| i.pixels.iter().all(|p| *p == [0.0; 3]))
            && let Ok(Some(next)) = self.capture_with_system_cursor(false)
        {
            return self.read_staging(next, scale, screen, area);
        }
        Ok(image)
    }

    fn duplicate_without_cursor(&mut self, id: u32) -> Result<Option<D3D11_TEXTURE2D_DESC>> {
        let mut frame = None;
        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
        let output = match &self.output {
            Some(duplication) => duplication.clone(),
            None => {
                let duplication = unsafe {
                    self.screen.DuplicateOutput1(
                        &self.device,
                        0,
                        &[DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_B8G8R8A8_UNORM],
                    )?
                };
                self.output = Some(duplication.clone());
                duplication
            }
        };
        unsafe {
            output.AcquireNextFrame(100, &mut info, &mut frame)?;
        }
        if info.LastMouseUpdateTime != 0 {
            self.hardware_pointer = info.PointerPosition.Visible.as_bool();
        }
        // Some drivers composite the pointer into the desktop texture. In that case
        // use Windows Graphics Capture to get a clean image instead of erasing pixels.
        if !self.hardware_pointer && cursor_on_display(id) {
            unsafe {
                output.ReleaseFrame()?;
            }
            return self.capture_with_system_cursor(false);
        }
        let copied = self.copy_frame(frame);
        unsafe {
            output.ReleaseFrame()?;
        }
        copied
    }

    fn capture_with_system_cursor(&mut self, cursor: bool) -> Result<Option<D3D11_TEXTURE2D_DESC>> {
        let stream = GraphicsStream::start(self, cursor, 0)?;
        let Some((frame, texture)) = stream.next(2000)? else {
            return Ok(None);
        };
        let copied = self.copy_frame(Some(texture.cast::<IDXGIResource>()?));
        frame.Close()?;
        copied
    }

    fn read_staging(
        &self,
        desc: D3D11_TEXTURE2D_DESC,
        scale: f32,
        screen: Screen,
        area: Area,
    ) -> Result<Option<Scene>> {
        if (desc.Width, desc.Height) != (screen.w, screen.h) {
            return Ok(None);
        }
        let texture = self.staging.as_ref().unwrap();
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe {
            self.context
                .Map(texture, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
        }
        let stride = map.RowPitch as usize;
        let len = stride * desc.Height as usize;
        let image = if !map.pData.is_null() && stride >= desc.Width as usize * 8 {
            // SAFETY: the staging texture stays mapped until all processing threads join.
            let bytes = unsafe { std::slice::from_raw_parts(map.pData.cast::<u8>(), len) };
            Scene::from_fp16(area, stride, bytes, scale).ok()
        } else {
            None
        };
        unsafe {
            self.context.Unmap(texture, 0);
        }
        Ok(image)
    }

    fn copy_frame(&mut self, frame: Option<IDXGIResource>) -> Result<Option<D3D11_TEXTURE2D_DESC>> {
        let Some(frame) = frame else { return Ok(None) };
        let src: ID3D11Texture2D = frame.cast()?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe {
            src.GetDesc(&mut desc);
        }
        if desc.Format != DXGI_FORMAT_R16G16B16A16_FLOAT {
            return Ok(None);
        }
        if self.staging.is_none() {
            desc.BindFlags = 0;
            desc.MiscFlags = 0;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            desc.Usage = D3D11_USAGE_STAGING;
            unsafe {
                self.device
                    .CreateTexture2D(&desc, None, Some(&mut self.staging))?;
            }
        }
        let Some(staging) = &self.staging else {
            return Ok(None);
        };
        let mut target = D3D11_TEXTURE2D_DESC::default();
        unsafe {
            staging.GetDesc(&mut target);
        }
        if (target.Width, target.Height) != (desc.Width, desc.Height) {
            return Ok(None);
        }
        unsafe {
            self.context.CopyResource(staging, &src);
        }
        Ok(Some(desc))
    }
}

/// Invert the per-monitor normalization used when capturing the FP16 desktop.
pub fn window_white_scale(hwnd: windows::Win32::Foundation::HWND) -> Option<f32> {
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFOEXW, MonitorFromWindow,
    };
    let mut monitor = MONITORINFOEXW::default();
    monitor.monitorInfo.cbSize = std::mem::size_of_val(&monitor) as u32;
    unsafe {
        let screen = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(screen, &mut monitor.monitorInfo)
            .ok()
            .ok()?;
        let mut request = white_request(&monitor.szDevice)?;
        (DisplayConfigGetDeviceInfo(&mut request.header) == 0 && request.SDRWhiteLevel > 0)
            .then_some(request.SDRWhiteLevel as f32 / 1000.0)
    }
}

// The white level belongs to the target path, not the GDI source or the primary display.
fn white_request(device: &[u16; 32]) -> Option<DISPLAYCONFIG_SDR_WHITE_LEVEL> {
    let (mut np, mut nm) = (0, 0);
    unsafe {
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm) != ERROR_SUCCESS {
            return None;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
        if QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut np,
            paths.as_mut_ptr(),
            &mut nm,
            modes.as_mut_ptr(),
            None,
        ) != ERROR_SUCCESS
        {
            return None;
        }
        for path in &paths[..np as usize] {
            let mut name = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            name.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size: std::mem::size_of_val(&name) as u32,
                adapterId: path.sourceInfo.adapterId,
                id: path.sourceInfo.id,
            };
            if DisplayConfigGetDeviceInfo(&mut name.header) != 0
                || name.viewGdiDeviceName.split(|&v| v == 0).next()
                    != device.split(|&v| v == 0).next()
            {
                continue;
            }
            return Some(DISPLAYCONFIG_SDR_WHITE_LEVEL {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL,
                    size: std::mem::size_of::<DISPLAYCONFIG_SDR_WHITE_LEVEL>() as u32,
                    adapterId: path.targetInfo.adapterId,
                    id: path.targetInfo.id,
                },
                SDRWhiteLevel: 0,
            });
        }
    }
    None
}

use windows::Graphics::Capture::{
    Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureSession,
};
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { windows::Win32::System::WinRT::RoUninitialize() }
    }
}

struct GraphicsStream {
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    token: i64,
    latest: Arc<(Mutex<Option<Direct3D11CaptureFrame>>, Condvar)>,
    _apartment: Apartment,
}

// Check the existing system permission first. Never prompt from a capture
// worker, and leave Windows' default indicator alone if access is unavailable.
fn borderless(session: &GraphicsCaptureSession) -> Result<bool> {
    use windows::Graphics::Capture::{GraphicsCaptureAccess, GraphicsCaptureAccessKind};
    use windows::Security::Authorization::AppCapabilityAccess::{
        AppCapability, AppCapabilityAccessStatus,
    };
    let capability = AppCapability::Create(&windows::core::HSTRING::from(
        "graphicsCaptureWithoutBorder",
    ))?;
    if capability.CheckAccess()? != AppCapabilityAccessStatus::Allowed {
        return Ok(false);
    }
    let access =
        GraphicsCaptureAccess::RequestAccessAsync(GraphicsCaptureAccessKind::Borderless)?.join()?;
    if access != AppCapabilityAccessStatus::Allowed {
        return Ok(false);
    }
    session.SetIsBorderRequired(false)?;
    Ok(!session.IsBorderRequired()?)
}
impl GraphicsStream {
    fn start(device_session: &Session, cursor: bool, fps: u32) -> Result<Self> {
        use windows::Foundation::TypedEventHandler;
        use windows::Graphics::{
            Capture::{
                Direct3D11CaptureFramePool, GraphicsCaptureItem,
                IDirect3D11CaptureFramePoolStatics2,
            },
            DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
        };
        use windows::Win32::System::WinRT::{
            Direct3D11::CreateDirect3D11DeviceFromDXGIDevice,
            Graphics::Capture::IGraphicsCaptureItemInterop, RO_INIT_MULTITHREADED,
            RoGetActivationFactory, RoInitialize,
        };
        use windows::core::{HSTRING, IInspectable, RuntimeName};

        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED)?;
        }
        let _apartment = Apartment;
        let monitor = unsafe { device_session.screen.GetDesc()?.Monitor };
        // Capture workers are short-lived. A process-global factory can outlive
        // GraphicsCapture.dll after the last worker calls RoUninitialize.
        let factory: IGraphicsCaptureItemInterop =
            unsafe { RoGetActivationFactory(&HSTRING::from(GraphicsCaptureItem::NAME))? };
        let item = unsafe { factory.CreateForMonitor::<GraphicsCaptureItem>(monitor)? };
        let device: IDXGIDevice = device_session.device.cast()?;
        let native: IDirect3DDevice =
            unsafe { CreateDirect3D11DeviceFromDXGIDevice(&device)? }.cast()?;
        let pool = unsafe {
            let factory: IDirect3D11CaptureFramePoolStatics2 =
                RoGetActivationFactory(&HSTRING::from(Direct3D11CaptureFramePool::NAME))?;
            let mut result = std::ptr::null_mut();
            // SAFETY: the factory and D3D device live through this call, and
            // from_raw takes ownership of the non-null COM reference on success.
            (factory.vtable().CreateFreeThreaded)(
                factory.as_raw(),
                native.as_raw(),
                DirectXPixelFormat::R16G16B16A16Float,
                if fps > 30 { 2 } else { 1 },
                item.Size()?,
                &mut result,
            )
            .ok()?;
            if result.is_null() {
                return Err(windows::core::Error::empty());
            }
            Direct3D11CaptureFramePool::from_raw(result)
        };
        let session = pool.CreateCaptureSession(&item)?;

        session.SetIsCursorCaptureEnabled(cursor)?;
        // Single frames (fps == 0) also start a WGC session. Configure it
        // before the first frame, including the recording selection preview.
        let border = borderless(&session);
        if fps > 30 {
            // Allow the display to produce another frame while the previous
            // texture is being copied. Older Windows builds lack this hint.
            let _ = session.SetMinUpdateInterval(windows::Foundation::TimeSpan::ZERO);
        }
        let latest = Arc::new((Mutex::new(None::<Direct3D11CaptureFrame>), Condvar::new()));
        let slots = Arc::clone(&latest);
        let token = pool.FrameArrived(&TypedEventHandler::<
            Direct3D11CaptureFramePool,
            IInspectable,
        >::new(move |sender, _| {
            let Some(pool) = sender.as_ref() else {
                return Ok(());
            };
            if let Ok(frame) = pool.TryGetNextFrame() {
                let previous = slots.0.lock().unwrap().replace(frame);
                slots.1.notify_one();
                if let Some(old) = previous {
                    let _ = old.Close();
                }
            }
            Ok(())
        }))?;
        let stream = Self {
            pool,
            session,
            token,
            latest,
            _apartment,
        };
        stream.session.StartCapture()?;
        if std::env::var_os("SHUNYING_TRACE").is_some() {
            crate::studio::trace(format!(
                "WGC fps={fps} cursor={cursor} borderless={border:?} border_required={:?}",
                stream.session.IsBorderRequired()
            ));
        }
        Ok(stream)
    }
    fn next(&self, timeout_ms: u64) -> Result<Option<(Direct3D11CaptureFrame, ID3D11Texture2D)>> {
        use windows::Win32::System::WinRT::Direct3D11::IDirect3DDxgiInterfaceAccess;
        let (lock, ready) = &*self.latest;
        let mut slot = lock.lock().unwrap();
        if slot.is_none() && timeout_ms > 0 {
            slot = ready
                .wait_timeout_while(slot, std::time::Duration::from_millis(timeout_ms), |s| {
                    s.is_none()
                })
                .unwrap()
                .0;
        }
        let Some(frame) = slot.take() else {
            return Ok(None);
        };
        drop(slot);
        let access: IDirect3DDxgiInterfaceAccess = frame.Surface()?.cast()?;
        let texture = unsafe { access.GetInterface::<ID3D11Texture2D>()? };
        Ok(Some((frame, texture)))
    }
}
impl Drop for GraphicsStream {
    fn drop(&mut self) {
        let _ = self.pool.RemoveFrameArrived(self.token);
        if let Some(frame) = self.latest.0.lock().unwrap().take() {
            let _ = frame.Close();
        }
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

use std::ffi::c_void;
unsafe extern "C" {
    fn shunying_converter_open(
        device: *mut c_void,
        w: u32,
        h: u32,
        width: u32,
        height: u32,
        white: f32,
        hdr: bool,
    ) -> *mut c_void;
    fn shunying_converter_read(
        converter: *mut c_void,
        frame: *mut c_void,
        area: *const D3D11_BOX,
        dst: *mut u8,
        length: usize,
    ) -> bool;
    fn shunying_converter_close(converter: *mut c_void);
}
struct VideoConverter(*mut c_void);
impl Drop for VideoConverter {
    fn drop(&mut self) {
        unsafe {
            shunying_converter_close(self.0);
        }
    }
}

/// A single WGC session serves the entire recording or scroll. Read only
/// the requested rectangle back from the GPU, never an extra desktop copy.
pub struct RegionStream {
    stream: GraphicsStream,
    converter: Option<VideoConverter>,
    device: Session,
    crop: D3D11_BOX,
    staging: ID3D11Texture2D,
    pub white_scale: f32,
    pub hdr: bool,
}
impl RegionStream {
    pub fn open(id: u32, x: u32, y: u32, w: u32, h: u32, cursor: bool, fps: u32) -> Result<Self> {
        let mut device = Session::open(id, true)?.ok_or_else(windows::core::Error::empty)?;
        let hdr = device.white.is_some();
        let white_scale = if let Some(req) = device.white.as_mut() {
            if unsafe { DisplayConfigGetDeviceInfo(&mut req.header) } != 0 || req.SDRWhiteLevel == 0
            {
                return Err(windows::core::Error::empty());
            }
            1000.0 / req.SDRWhiteLevel as f32
        } else {
            1.
        };
        let stream = GraphicsStream::start(&device, cursor, fps)?;
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_R16G16B16A16_FLOAT,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_STAGING,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..Default::default()
        };
        let mut staging = None;
        unsafe {
            device
                .device
                .CreateTexture2D(&desc, None, Some(&mut staging))?;
        }
        let crop = D3D11_BOX {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
            front: 0,
            back: 1,
        };
        Ok(Self {
            stream,
            converter: None,
            device,
            crop,
            staging: staging.unwrap(),
            white_scale,
            hdr,
        })
    }

    /// Only the video recorder requests packed frames. Screenshots and scroll
    /// keep full RGBAHalf. Unsupported GPU drivers use the original CPU path.
    pub fn pack_video(&mut self, width: u32, height: u32, hdr: bool) -> bool {
        let w = self.crop.right - self.crop.left;
        let h = self.crop.bottom - self.crop.top;
        if width < w
            || height < h
            || width > w + 1
            || height > h + 1
            || (hdr && (!width.is_multiple_of(2) || !height.is_multiple_of(2)))
        {
            return false;
        }
        // The D3D device outlives this converter. Its source texture stays
        // borrowed only until the GPU copy is submitted.
        let ptr = unsafe {
            shunying_converter_open(
                self.device.device.as_raw(),
                w,
                h,
                width,
                height,
                self.white_scale,
                hdr,
            )
        };
        if ptr.is_null() {
            return false;
        }
        self.converter = Some(VideoConverter(ptr));
        true
    }

    pub fn read(
        &mut self,
        dst: &mut [u8],
        timeout_ms: u64,
        timestamp_ns: &mut u64,
    ) -> Result<bool> {
        let Some((frame, texture)) = self.stream.next(timeout_ms)? else {
            return Ok(false);
        };
        *timestamp_ns = frame.SystemRelativeTime()?.ticks() as u64 * 100;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe {
            texture.GetDesc(&mut desc);
        }
        let row = (self.crop.right - self.crop.left) as usize * 8;
        let height = (self.crop.bottom - self.crop.top) as usize;
        if self.crop.right > desc.Width
            || self.crop.bottom > desc.Height
            || desc.Format != DXGI_FORMAT_R16G16B16A16_FLOAT
            || (self.converter.is_none() && dst.len() != row * height)
        {
            let _ = frame.Close();
            return Err(windows::core::Error::empty());
        }
        if let Some(converter) = &self.converter {
            let ok = unsafe {
                shunying_converter_read(
                    converter.0,
                    texture.as_raw(),
                    &self.crop,
                    dst.as_mut_ptr(),
                    dst.len(),
                )
            };
            frame.Close()?;
            return if ok {
                Ok(true)
            } else {
                Err(windows::core::Error::empty())
            };
        }
        let ctx = &self.device.context;
        unsafe {
            ctx.CopySubresourceRegion(&self.staging, 0, 0, 0, 0, &texture, 0, Some(&self.crop));
        }
        frame.Close()?;
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe {
            ctx.Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            let stride = map.RowPitch as usize;
            for (y, out) in dst.chunks_exact_mut(row).enumerate() {
                let src = std::slice::from_raw_parts(map.pData.cast::<u8>().add(y * stride), row);
                out.copy_from_slice(src);
            }
            ctx.Unmap(&self.staging, 0);
        }
        Ok(true)
    }
}
