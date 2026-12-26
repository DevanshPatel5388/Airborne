//! A picture that floats over everything: a layered window that never takes
//! focus and lets clicks through, except over the pill's own buttons.

use tiny_skia::Pixmap;
use windows::Win32::Foundation::{COLORREF, HWND, POINT, SIZE};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GWL_EXSTYLE, GetWindowLongPtrW, HWND_TOPMOST, SW_HIDE, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos, ShowWindow, ULW_ALPHA,
    UpdateLayeredWindow, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::w;

use super::{CLASS, instance};

pub struct Overlay {
    pub hwnd: HWND,
    dc: HDC,
    bitmap: Option<(HBITMAP, *mut u8, i32, i32)>,
    pub shown: bool,
    clickable: bool,
}

impl Overlay {
    pub fn new() -> windows::core::Result<Overlay> {
        // SAFETY: the class is registered; plain window and DC creation.
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                CLASS,
                w!("Keshav"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(instance()),
                None,
            )?;
            Ok(Overlay {
                hwnd,
                dc: CreateCompatibleDC(None),
                bitmap: None,
                shown: false,
                clickable: false,
            })
        }
    }

    /// Show `picture` with its top-left at `at` (physical pixels).
    pub fn show(&mut self, picture: &Pixmap, at: (i32, i32)) {
        let (w, h) = (picture.width() as i32, picture.height() as i32);
        // SAFETY: the DIB holds its size in 32-bit pixels; it is only
        // written here, on the thread that owns the window.
        unsafe {
            if self.bitmap.is_none_or(|(_, _, bw, bh)| bw != w || bh != h) {
                let info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w,
                        biHeight: -h,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut bits = std::ptr::null_mut();
                let Ok(new) = CreateDIBSection(Some(self.dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
                    return;
                };
                SelectObject(self.dc, new.into());
                if let Some((old, ..)) = self.bitmap.replace((new, bits as *mut u8, w, h)) {
                    let _ = DeleteObject(old.into());
                }
            }
            let Some((_, bits, ..)) = self.bitmap else { return };
            let out = std::slice::from_raw_parts_mut(bits, (w * h * 4) as usize);
            for (o, i) in out.chunks_exact_mut(4).zip(picture.data().chunks_exact(4)) {
                o.copy_from_slice(&[i[2], i[1], i[0], i[3]]);
            }
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&POINT { x: at.0, y: at.1 }),
                Some(&SIZE { cx: w, cy: h }),
                Some(self.dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            if !self.shown {
                self.shown = true;
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                self.raise();
            }
        }
    }

    pub fn raise(&self) {
        // SAFETY: plain call on our own window.
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    pub fn hide(&mut self) {
        if std::mem::take(&mut self.shown) {
            // SAFETY: as above.
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }

    /// Take clicks (the pointer is over a button) or let them through.
    pub fn clickable(&mut self, on: bool) {
        if on == self.clickable {
            return;
        }
        self.clickable = on;
        // SAFETY: as above.
        unsafe {
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let t = WS_EX_TRANSPARENT.0 as isize;
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, if on { ex & !t } else { ex | t });
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        // SAFETY: each is ours and freed once.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            let _ = DeleteDC(self.dc);
            if let Some((b, ..)) = self.bitmap {
                let _ = DeleteObject(b.into());
            }
        }
    }
}
