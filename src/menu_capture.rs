//! The AppKit tracking loop pauses normal event dispatch. Freeze while the
//! popup is still visible and deliver the result after tracking has ended.
use super::{Job, freeze};
use crate::{controls, desktop};
use std::{
    cell::RefCell,
    ffi::c_void,
    sync::mpsc::{self, Receiver, Sender},
    time::Instant,
};

struct Pending {
    dispatch: Sender<Job>,
    wake: cpui::Waker,
    rx: Option<Receiver<Job>>,
    result: Option<Job>,
    cursor: bool,
    hdr: bool,
    multi: bool,
}
unsafe extern "C" {
    fn shunying_track_menus(
        ctx: *const c_void,
        sig: u32,
        id: u32,
        start: extern "C" fn(*const c_void) -> bool,
        complete: extern "C" fn(*const c_void) -> bool,
        done: extern "C" fn(*const c_void),
    ) -> *mut c_void;
    fn shunying_untrack_menus(handle: *mut c_void);
}
fn access<T: Default>(ptr: *const c_void, task: impl FnOnce(&mut Pending) -> T) -> T {
    let pending = unsafe { &*ptr.cast::<RefCell<Pending>>() };
    pending
        .try_borrow_mut()
        .map(|mut p| task(&mut p))
        .unwrap_or_default()
}
extern "C" fn take(ptr: *const c_void) -> bool {
    access(ptr, |p| {
        let mut screens = desktop::monitors();
        if screens.is_empty() {
            return false;
        }
        if !p.multi {
            screens.truncate(1)
        }
        let hdr = p.hdr;
        let (tx, rx) = mpsc::channel();
        let cursor = p.cursor;
        let start = Instant::now();
        p.rx = Some(rx);
        std::thread::spawn(move || {
            let frame = freeze(screens, cursor, hdr, false, start, None);
            let _ = tx.send(frame);
        });
        true
    })
}
extern "C" fn prepared(ptr: *const c_void) -> bool {
    access(ptr, |p| {
        if let Some(rx) = &p.rx {
            match rx.try_recv() {
                Ok(frame) => {
                    p.result = Some(frame);
                    p.rx = None;
                    true
                }
                Err(mpsc::TryRecvError::Empty) => false,
                _ => {
                    p.rx = None;
                    true
                }
            }
        } else {
            true
        }
    })
}
extern "C" fn ended(ptr: *const c_void) {
    access(ptr, |p| {
        if let Some(frame) = p.result.take() {
            let _ = p.dispatch.send(frame);
            p.wake.wake()
        } else if let Some(rx) = p.rx.take() {
            let tx = p.dispatch.clone();
            let wake = p.wake.clone();
            std::thread::spawn(move || {
                if let Ok(frame) = rx.recv() {
                    let _ = tx.send(frame);
                    wake.wake()
                }
            });
        }
    })
}
pub(super) struct Observer {
    handle: *mut c_void,
    _pending: Box<RefCell<Pending>>,
    pub key: String,
    pub cursor: bool,
    pub hdr: bool,
    pub multi: bool,
}
impl Observer {
    pub fn new(
        key: String,
        cursor: bool,
        hdr: bool,
        multi: bool,
        dispatch: Sender<Job>,
        wake: cpui::Waker,
    ) -> Option<Self> {
        let id = controls::parse(&key).ok()?.id();
        let pending = Box::new(RefCell::new(Pending {
            cursor,
            hdr,
            multi,
            dispatch,
            wake,
            rx: None,
            result: None,
        }));
        let handle = unsafe {
            shunying_track_menus(
                std::ptr::from_ref(&*pending).cast(),
                u32::from_be_bytes(*b"htrs"),
                id,
                take,
                prepared,
                ended,
            )
        };
        Some(Self {
            handle,
            _pending: pending,
            key,
            cursor,
            hdr,
            multi,
        })
    }
}
impl Drop for Observer {
    fn drop(&mut self) {
        unsafe { shunying_untrack_menus(self.handle) }
    }
}
