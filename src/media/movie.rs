// SPDX-License-Identifier: Apache-2.0
// Modified for Shunying since the 0.3.9 reference. See docs/lineage.json and NOTICE.txt.
//! AVAssetWriter accepts the source timeline directly, including a held final frame.
use super::Region;
use std::ffi::{CString, c_char, c_void};
use std::path::Path;
use std::ptr::NonNull;

unsafe extern "C" {
    fn shunying_movie_open(
        path: *const c_char,
        w: u32,
        h: u32,
        fps: i32,
        hdr: bool,
        bitrate: u64,
    ) -> *mut c_void;
    fn shunying_movie_send(handle: *mut c_void, bytes: *const u8, len: usize, slot: i64) -> bool;
    fn shunying_movie_close(handle: *mut c_void, end: i64) -> bool;
}

pub struct Movie(NonNull<c_void>);
impl Movie {
    pub fn open(path: &Path, r: Region, bitrate: u64) -> Option<Self> {
        let path = CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
        // The native writer copies the path and is owned by this recording thread.
        NonNull::new(unsafe {
            shunying_movie_open(path.as_ptr(), r.w, r.h, r.fps as i32, r.hdr, bitrate)
        })
        .map(Self)
    }
    pub fn submit(&mut self, bytes: &[u8], slot: u64) -> Result<(), String> {
        // The input is copied into a retained pixel buffer during the call.
        if unsafe { shunying_movie_send(self.0.as_ptr(), bytes.as_ptr(), bytes.len(), slot as i64) }
        {
            Ok(())
        } else {
            Err("AVAssetWriter could not submit the frame".into())
        }
    }
    pub fn finish(self, end: u64) -> Result<(), String> {
        let ptr = self.0.as_ptr();
        std::mem::forget(self);
        // The native close consumes the handle even if the output failed.
        if unsafe { shunying_movie_close(ptr, end as i64) } {
            Ok(())
        } else {
            Err("AVAssetWriter could not save the movie".into())
        }
    }
}
impl Drop for Movie {
    fn drop(&mut self) {
        unsafe {
            shunying_movie_close(self.0.as_ptr(), 0);
        }
    }
}
