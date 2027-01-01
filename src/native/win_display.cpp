// SPDX-License-Identifier: Apache-2.0
// Modified for Shunying since the 0.3.9 reference. See docs/lineage.json and NOTICE.txt.
// The CPUI layered window renders controls in 8-bit sRGB. Put the frozen visual
// immediately below it, so DWM composites annotations without clipping the scene.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <commctrl.h>
#include <dwmapi.h>
#include <d3d11.h>
#include <d3dcompiler.h>
#include <dxgi1_4.h>
#include <dcomp.h>
#include <wrl/client.h>
#include <memory>
#include <new>

using Microsoft::WRL::ComPtr;

namespace {
constexpr UINT_PTR subclass_id = 0x534859;
constexpr char shader[] = R"(
Texture2D<float4> pixels : register(t0);
cbuffer Display : register(b0) { float white; }
float4 vertex(uint i : SV_VertexID) : SV_Position {
    return float4(i == 2 ? 3 : -1, i == 1 ? 3 : -1, 0, 1);
}
float4 decode(float4 p : SV_Position) : SV_Target {
    // ST 2084 to linear Rec.2020. The stored reference white is 203 nits.
    float3 v = pow(pixels.Load(int3(p.xy, 0)).rgb, 32.0 / 2523.0);
    float3 rgb = pow(max(v - 3424.0/4096.0, 0) / (2413.0/128 - (2392.0/128) * v),
                     16384.0/2610.0) * (10000.0 / 203.0) * white;
    const float3x3 to709 = {1.660491, -0.587641, -0.072850,
                           -0.124550,  1.132900, -0.008349,
                           -0.018151, -0.100579,  1.118730};
    return float4(mul(to709, rgb), 1);
}
)";

struct Renderer {
    ComPtr<ID3D11Device> device;
    ComPtr<ID3D11DeviceContext> context;
    ComPtr<IDXGIFactory2> factory;
    ComPtr<IDCompositionDevice> composition;
    ComPtr<ID3D11VertexShader> vertex;
    ComPtr<ID3D11PixelShader> pixel;
    bool init() {
        ComPtr<IDXGIDevice> dxgi;
        ComPtr<IDXGIAdapter> adapter;
        return SUCCEEDED(D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT, nullptr, 0, D3D11_SDK_VERSION,
            &device, nullptr, &context))
            && SUCCEEDED(device.As(&dxgi))
            && SUCCEEDED(dxgi->GetAdapter(&adapter))
            && SUCCEEDED(adapter->GetParent(IID_PPV_ARGS(&factory)))
            && SUCCEEDED(DCompositionCreateDevice(dxgi.Get(), IID_PPV_ARGS(&composition)));
    }

    bool init_hdr() {
        if (pixel) return true;
        ComPtr<ID3DBlob> vs, ps;
        return SUCCEEDED(D3DCompile(shader, sizeof(shader)-1, nullptr, nullptr, nullptr,
                                    "vertex", "vs_4_0", 0, 0, &vs, nullptr))
            && SUCCEEDED(D3DCompile(shader, sizeof(shader)-1, nullptr, nullptr, nullptr,
                                    "decode", "ps_4_0", 0, 0, &ps, nullptr))
            && SUCCEEDED(device->CreateVertexShader(vs->GetBufferPointer(),
                            vs->GetBufferSize(), nullptr, &vertex))
            && SUCCEEDED(device->CreatePixelShader(ps->GetBufferPointer(),
                            ps->GetBufferSize(), nullptr, &pixel));
    }

    // Decode once at source resolution. DWM retains the result during drags
    // and zooms. Never read back or re-encode full-screen pixels on mouse moves.
    bool upload(IDXGISwapChain1* swap, const void* data, UINT w, UINT h, bool hdr, float white) {
        ComPtr<ID3D11Texture2D> destination;
        if (FAILED(swap->GetBuffer(0, IID_PPV_ARGS(&destination)))) return false;
        if (!hdr) {
            context->UpdateSubresource(destination.Get(), 0, nullptr, data, w * 4, 0);
            return SUCCEEDED(swap->Present(0, 0));
        }
        if (!init_hdr()) return false;
        D3D11_TEXTURE2D_DESC desc = {};
        desc.Width = w;
        desc.Height = h;
        desc.MipLevels = desc.ArraySize = desc.SampleDesc.Count = 1;
        desc.Format = DXGI_FORMAT_R16G16B16A16_UNORM;
        desc.Usage = D3D11_USAGE_IMMUTABLE;
        desc.BindFlags = D3D11_BIND_SHADER_RESOURCE;
        D3D11_SUBRESOURCE_DATA source = {data, w * 8, 0};
        ComPtr<ID3D11Texture2D> texture;
        ComPtr<ID3D11ShaderResourceView> input;
        ComPtr<ID3D11RenderTargetView> output;
        ComPtr<ID3D11Buffer> constants;
        float values[4] = {white, 0, 0, 0};
        D3D11_BUFFER_DESC cb = {sizeof(values), D3D11_USAGE_IMMUTABLE, D3D11_BIND_CONSTANT_BUFFER};
        D3D11_SUBRESOURCE_DATA params = {values, 0, 0};
        if (FAILED(device->CreateTexture2D(&desc, &source, &texture))
            || FAILED(device->CreateShaderResourceView(texture.Get(), nullptr, &input))
            || FAILED(device->CreateBuffer(&cb, &params, &constants))
            || FAILED(device->CreateRenderTargetView(destination.Get(), nullptr, &output))) return false;

        D3D11_VIEWPORT vp = {0, 0, float(w), float(h), 0, 1};
        context->RSSetViewports(1, &vp);
        context->OMSetRenderTargets(1, output.GetAddressOf(), nullptr);
        context->IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        context->VSSetShader(vertex.Get(), nullptr, 0);
        context->PSSetShader(pixel.Get(), nullptr, 0);
        context->PSSetShaderResources(0, 1, input.GetAddressOf());
        context->PSSetConstantBuffers(0, 1, constants.GetAddressOf());
        context->Draw(3, 0);
        context->ClearState();
        return SUCCEEDED(swap->Present(0, 0));
    }
};

Renderer *shared_renderer(){
    // All windows are managed by CPUI's one UI thread. Reuse the device and shaders.
    static std::unique_ptr<Renderer> renderer;
    if (!renderer || FAILED(renderer->device->GetDeviceRemovedReason())) {
        std::unique_ptr<Renderer> next(new (std::nothrow) Renderer());
        if (!next || !next->init()) return nullptr;
        renderer = std::move(next);
    }
    return renderer.get();
}

void disable_transitions(HWND hwnd) {
    const BOOL disable = TRUE;
    DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED, &disable, sizeof(disable));
}

struct CaptureState {
    RECT bounds;
    LPARAM pointer = 0;
    bool inside = false;
};

// A capture canvas has a fixed physical rectangle for its entire lifetime.
// Allow winit to process WM_DPICHANGED for text and input scaling, but do not
// let its suggested new window size stretch the already captured desktop.
LRESULT CALLBACK capture_bounds(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp, UINT_PTR id, DWORD_PTR data) {
    auto* state = reinterpret_cast<CaptureState*>(data);
    if (msg == WM_MOUSEMOVE) {
        // The whole canvas is one widget. Forward both direct and backdrop
        // movement to winit, coalescing requests and ignoring synthetic repeats.
        if (!state->inside || state->pointer != lp) {
            state->inside = true;
            state->pointer = lp;
            RedrawWindow(hwnd, nullptr, nullptr, RDW_INTERNALPAINT);
        }
    } else if (msg == WM_MOUSELEAVE) {
        state->inside = false;
    } else if (msg == WM_WINDOWPOSCHANGING) {
        const auto* bounds = &state->bounds;
        auto* pos = reinterpret_cast<WINDOWPOS*>(lp);
        if (!(pos->flags & SWP_NOMOVE)) {
            pos->x = bounds->left;
            pos->y = bounds->top;
        }
        if (!(pos->flags & SWP_NOSIZE)) {
            pos->cx = bounds->right - bounds->left;
            pos->cy = bounds->bottom - bounds->top;
        }
    } else if (msg == WM_NCDESTROY) {
        RemoveWindowSubclass(hwnd, capture_bounds, id);
        delete state;
    }
    return DefSubclassProc(hwnd, msg, wp, lp);
}

// A fully transparent layered pixel does not receive mouse input. Let the
// backing window deliver it to the same-size controls without compositing a
// black hit-test veil over every pixel (which compounds on recapture).
LRESULT CALLBACK route_input(HWND back, UINT msg, WPARAM wp, LPARAM lp, UINT_PTR id, DWORD_PTR data) {
    HWND front = reinterpret_cast<HWND>(data);
    switch (msg) {
        case WM_NCHITTEST: return HTCLIENT;
        case WM_MOUSEACTIVATE: return MA_NOACTIVATE;
        case WM_SETCURSOR: return SendMessageW(front, msg, reinterpret_cast<WPARAM>(front), lp);
        case WM_MOUSEMOVE: {
            TRACKMOUSEEVENT leave = {sizeof(leave), TME_LEAVE, back, 0};
            TrackMouseEvent(&leave);
            break;
        }
        case WM_LBUTTONDOWN:
        case WM_RBUTTONDOWN:
        case WM_MBUTTONDOWN:
            SetForegroundWindow(front);
            SendMessageW(front, WM_MOUSEMOVE, wp, lp);
            break;
        case WM_MOUSELEAVE:
        case WM_LBUTTONUP:
        case WM_RBUTTONUP:
        case WM_MBUTTONUP:
        case WM_MOUSEWHEEL:
        case WM_MOUSEHWHEEL:
            break;
        case WM_NCDESTROY:
            RemoveWindowSubclass(back, route_input, id);
            return DefSubclassProc(back, msg, wp, lp);
        default:
            return DefSubclassProc(back, msg, wp, lp);
    }
    return SendMessageW(front, msg, wp, lp);
}

struct Layer {
    HWND back = nullptr;
    UINT width, height;
    LONG last_w = 0, last_h = 0;
    float x=0, y=0, span_x=1, span_y=1;
    bool frame(LONG w,LONG h){
        D2D_MATRIX_3X2_F m={span_x*w/width,0,0,span_y*h/height,x*w,y*h};
        if(FAILED(visual->SetTransform(m))||FAILED(composition->Commit()))return false;
        last_w=w;last_h=h;return true;
    }
    ComPtr<IDCompositionDevice> composition;
    ComPtr<IDCompositionTarget> target;
    ComPtr<IDCompositionVisual> visual;
    ComPtr<IDCompositionEffectGroup> opacity;
    ComPtr<IDXGISwapChain1> swap;
    ComPtr<IDCompositionVisual> root, ink;
    ComPtr<IDXGISwapChain1> inkSwap;
    UINT inkW=0, inkH=0;

    bool present(Renderer &renderer,const uint16_t *pixels,UINT ox,UINT oy,UINT w,UINT h){
        // Grow in steps during a drag. Only upload the bounding rectangle
        // of the annotation layer, never the captured desktop.
        if(!inkSwap || w>inkW || h>inkH){
            DXGI_SWAP_CHAIN_DESC1 desc{};
            desc.Width=std::max(inkW,(w+127u)&~127u);
            desc.Height=std::max(inkH,(h+127u)&~127u);
            desc.Format=DXGI_FORMAT_R16G16B16A16_FLOAT;
            desc.SampleDesc.Count=1;
            desc.BufferUsage=DXGI_USAGE_RENDER_TARGET_OUTPUT;
            desc.BufferCount=2;
            desc.Scaling=DXGI_SCALING_STRETCH;
            desc.SwapEffect=DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL;
            desc.AlphaMode=DXGI_ALPHA_MODE_PREMULTIPLIED;
            ComPtr<IDXGISwapChain1> next;
            ComPtr<IDXGISwapChain3> colors;
            if(FAILED(renderer.factory->CreateSwapChainForComposition(renderer.device.Get(),&desc,nullptr,&next))
               || FAILED(next.As(&colors))
               || FAILED(colors->SetColorSpace1(DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709)))return false;
            if(!ink){
                ComPtr<IDCompositionVisual> v;
                if(FAILED(composition->CreateVisual(&v))||FAILED(root->AddVisual(v.Get(),FALSE,nullptr)))return false;
                ink=v;
            }
            if(FAILED(ink->SetContent(next.Get())))return false;
            inkSwap=next;inkW=desc.Width;inkH=desc.Height;
        }
        ComPtr<ID3D11Texture2D> texture;
        if(FAILED(inkSwap->GetBuffer(0,IID_PPV_ARGS(&texture))))return false;
        D3D11_BOX range={0,0,0,w,h,1};
        renderer.context->UpdateSubresource(texture.Get(),0,&range,pixels,w*8,0);
        D2D_RECT_F clip={0,0,float(w),float(h)};
        return SUCCEEDED(ink->SetClip(clip)) && SUCCEEDED(ink->SetOffsetX(float(ox)))
            && SUCCEEDED(ink->SetOffsetY(float(oy))) && SUCCEEDED(inkSwap->Present(0,0))
            && SUCCEEDED(composition->Commit());
    }
    ~Layer() {
        if (back) DestroyWindow(back);
    }
    bool init(HWND front, Renderer& renderer, const void* data, UINT w, UINT h, bool hdr, float white) {
        width = w;
        height = h;
        composition = renderer.composition;
        // Create the backing surface on the same monitor as its controls.
        RECT r;
        if (!GetWindowRect(front, &r)) return false;
        back = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP, L"STATIC", L"", WS_POPUP,
                            r.left, r.top, r.right - r.left, r.bottom - r.top,
                            nullptr, nullptr, GetModuleHandleW(nullptr), nullptr);
        if (!back) return false;
        disable_transitions(back);
        DXGI_SWAP_CHAIN_DESC1 desc = {};
        desc.Width = w;
        desc.Height = h;
        desc.Format = hdr ? DXGI_FORMAT_R16G16B16A16_FLOAT : DXGI_FORMAT_R8G8B8A8_UNORM;
        desc.SampleDesc.Count = 1;
        desc.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
        desc.BufferCount = 2;
        desc.Scaling = DXGI_SCALING_STRETCH;
        desc.SwapEffect = DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL;
        desc.AlphaMode = DXGI_ALPHA_MODE_PREMULTIPLIED;
        ComPtr<IDXGISwapChain3> colors;
        return SUCCEEDED(renderer.factory->CreateSwapChainForComposition(
                    renderer.device.Get(), &desc, nullptr, &swap))
            && (!hdr || (SUCCEEDED(swap.As(&colors))
                && SUCCEEDED(colors->SetColorSpace1(DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709))))
            && renderer.upload(swap.Get(), data, w, h, hdr, white)
            && SUCCEEDED(composition->CreateTargetForHwnd(back, TRUE, &target))
            && SUCCEEDED(composition->CreateVisual(&visual))
            && SUCCEEDED(composition->CreateEffectGroup(&opacity))
            && SUCCEEDED(opacity->SetOpacity(1.f))
            && SUCCEEDED(visual->SetEffect(opacity.Get()))
            && SUCCEEDED(visual->SetContent(swap.Get()))
            && SUCCEEDED(composition->CreateVisual(&root))
            && SUCCEEDED(root->AddVisual(visual.Get(),TRUE,nullptr))
            && SUCCEEDED(target->SetRoot(root.Get()))
            && SUCCEEDED(composition->Commit());
    }

    bool sync(HWND front) {
        if(!back)return true;
        RECT r;
        if (!IsWindowVisible(front) || IsIconic(front) || !GetWindowRect(front, &r)) {
            ShowWindow(back, SW_HIDE);
            return true;
        }
        LONG w = r.right - r.left, h = r.bottom - r.top;
        if ((w != last_w || h != last_h) && !frame(w,h))return false;
        return SetWindowPos(back, front, r.left, r.top, w, h,
                            SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER) != FALSE;
    }
};

LRESULT CALLBACK track(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp, UINT_PTR id, DWORD_PTR data) {
    Layer* layer = reinterpret_cast<Layer*>(data);
    if (msg == WM_MOUSELEAVE) {
        POINT pt;
        if (GetCursorPos(&pt) && WindowFromPoint(pt) == layer->back) return 0;
    }
    if (msg == WM_NCDESTROY) {
        RemoveWindowSubclass(hwnd, track, id);
        delete layer;
    } else if (msg == WM_WINDOWPOSCHANGED) {
        layer->sync(hwnd);
    } else if (msg == WM_SHOWWINDOW && !wp) {
        if(layer->back)ShowWindow(layer->back, SW_HIDE);
    }
    return DefSubclassProc(hwnd, msg, wp, lp);
}
} // namespace

extern "C" bool shunying_place_capture(HWND hwnd, int x, int y, int w, int h, bool focus) {
    if (w <= 0 || h <= 0 || GetWindowThreadProcessId(hwnd, nullptr) != GetCurrentThreadId())
        return false;
    const RECT target = {x, y, x + w, y + h};
    DWORD_PTR existing = 0;
    if (GetWindowSubclass(hwnd, capture_bounds, subclass_id, &existing)) {
        *reinterpret_cast<CaptureState*>(existing) = CaptureState{target};
    } else {
        std::unique_ptr<CaptureState> state(new (std::nothrow) CaptureState{target});
        if (!state || !SetWindowSubclass(hwnd, capture_bounds, subclass_id,
                                        reinterpret_cast<DWORD_PTR>(state.get()))) return false;
        state.release(); // Released on WM_NCDESTROY, also on the CPU fallback path.
        disable_transitions(hwnd);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, GetWindowLongPtrW(hwnd, GWL_EXSTYLE) | WS_EX_TOOLWINDOW);
    }
    UINT flags = SWP_SHOWWINDOW | (focus ? 0 : SWP_NOACTIVATE);
    if (!SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, flags)) return false;
    if (focus) SetForegroundWindow(hwnd);
    RECT actual;
    return GetWindowRect(hwnd, &actual) && EqualRect(&actual, &target);
}

extern "C" bool shunying_show_windows_image(HWND hwnd, const void* data, UINT w, UINT h, bool hdr,
                                          float white) {
    if (GetWindowThreadProcessId(hwnd, nullptr) != GetCurrentThreadId()) return false;
    DWORD_PTR existing = 0;
    auto renderer=shared_renderer();
    if(!renderer)return false;
    if (GetWindowSubclass(hwnd, track, subclass_id, &existing)) {
        Layer* layer = reinterpret_cast<Layer*>(existing);
        return layer->width == w && layer->height == h &&
            renderer->upload(layer->swap.Get(), data, w, h, hdr, white);
    }
    std::unique_ptr<Layer> layer(new (std::nothrow) Layer());
    if (!layer || !layer->init(hwnd, *renderer, data, w, h, hdr, white) || !layer->sync(hwnd)) return false;
    if (!SetWindowSubclass(layer->back, route_input, subclass_id, reinterpret_cast<DWORD_PTR>(hwnd)))
        return false;
    if (!SetWindowSubclass(hwnd, track, subclass_id, reinterpret_cast<DWORD_PTR>(layer.get())))
        return false;
    layer.release(); // The subclass owns the layer until WM_NCDESTROY.
    return true;
}

extern "C" void shunying_windows_opacity(HWND hwnd, float value) {
    DWORD_PTR data = 0;
    if (GetWindowSubclass(hwnd, track, subclass_id, &data)) {
        Layer* layer = reinterpret_cast<Layer*>(data);
        layer->opacity->SetOpacity(value);
        layer->composition->Commit();
    }
}

extern "C" void shunying_windows_passthrough(HWND hwnd, bool enabled) {
    DWORD_PTR data = 0;
    if (!GetWindowSubclass(hwnd, track, subclass_id, &data)) return;
    HWND back = reinterpret_cast<Layer*>(data)->back;
    LONG_PTR style = GetWindowLongPtrW(back, GWL_EXSTYLE);
    const LONG_PTR mask = WS_EX_TRANSPARENT | WS_EX_LAYERED;
    LONG_PTR next = enabled ? style | mask : style & ~mask;
    if (next == style) return;
    SetWindowLongPtrW(back, GWL_EXSTYLE, next);
    if (enabled) SetLayeredWindowAttributes(back, 0, 255, LWA_ALPHA);
}

extern "C" HWND sy_hwnd(const char *);
extern "C" void sy_viewport(const char *title,float x,float y,float w,float h){
    HWND hwnd=sy_hwnd(title);
    DWORD_PTR d=0;
    if (!hwnd||w<=0||h<=0||!GetWindowSubclass(hwnd,track,subclass_id,&d))return;
    Layer *layer=reinterpret_cast<Layer*>(d);RECT rect;
    if(!GetWindowRect(hwnd,&rect))return;
    const float sx=(rect.right-rect.left)/w,sy=(rect.bottom-rect.top)/h;
    D2D_MATRIX_3X2_F m={sx/layer->width,0,0,sy/layer->height,-x*sx,-y*sy};
    if(SUCCEEDED(layer->visual->SetTransform(m)))layer->composition->Commit();
}

// Free-standing editor windows must not inherit the fullscreen capture bounds hook.
extern "C" void sy_place_editor(const char *name,int x,int y,int w,int h){
    HWND hwnd=sy_hwnd(name);if(!hwnd)return;
    disable_transitions(hwnd);
    SetWindowPos(hwnd,HWND_TOPMOST,x,y,w,h,SWP_SHOWWINDOW);
    SetForegroundWindow(hwnd);
}
extern "C" void sy_image_frame(const char *name,float x,float y,float w,float h){
    HWND hwnd=sy_hwnd(name);
    DWORD_PTR data=0;
    RECT r;
    if(!hwnd||!GetWindowSubclass(hwnd,track,subclass_id,&data)||!GetClientRect(hwnd,&r))return;
    Layer *layer=reinterpret_cast<Layer*>(data);
    layer->x=x;layer->y=y;layer->span_x=w;layer->span_y=h;
    layer->frame(r.right,r.bottom);
}

extern "C" bool sy_present_ink(const char *name, const uint16_t *data, UINT x, UINT y,
                               UINT width, UINT height, bool live){
    HWND hwnd=sy_hwnd(name);
    if(!hwnd || GetWindowThreadProcessId(hwnd,nullptr)!=GetCurrentThreadId())return false;
    DWORD_PTR d=0;
    GetWindowSubclass(hwnd,track,subclass_id,&d);
    Layer *layer=reinterpret_cast<Layer*>(d);
    if(!data){
        if(layer && layer->ink){
            layer->root->RemoveVisual(layer->ink.Get());
            layer->composition->Commit();
            layer->ink.Reset();layer->inkSwap.Reset();
        }
        return true;
    }
    auto renderer=shared_renderer();
    if(!renderer)return false;
    if(!layer){
        if(!live)return false;
        auto created=std::unique_ptr<Layer>(new(std::nothrow) Layer());
        if(!created)return false;
        created->composition=renderer->composition;
        if(FAILED(created->composition->CreateTargetForHwnd(hwnd,TRUE,&created->target))
             || FAILED(created->composition->CreateVisual(&created->root))
             || FAILED(created->target->SetRoot(created->root.Get()))
             || !SetWindowSubclass(hwnd,track,subclass_id,reinterpret_cast<DWORD_PTR>(created.get())))return false;
        layer=created.release();
    }
    return layer->present(*renderer,data,x,y,width,height);
}
