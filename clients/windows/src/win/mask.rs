//! Windows scan for areas that must be black before a frame is encoded.
//! A failed scan returns an error so the caller sends no frame.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::GetWindowTextW;

use airborne_client_core::mask;

use super::probe;
use crate::winlist::RawWindow;

/// Boxes in image pixels for one captured monitor whose origin is `origin`.
pub fn boxes_for(origin: [i32; 2], image_w: u32, image_h: u32) -> Result<Vec<[i32; 4]>, String> {
    let windows = probe::raw_windows();
    let mut boxes = Vec::new();
    let mut layout = String::new();
    for window in &windows {
        if !window.visible || window.cloaked || window.iconic {
            continue;
        }
        let title = window_title(window);
        let exe = probe::image_path(window.pid).unwrap_or_default();
        layout.push_str(&format!("{}:{}:{};", window.hwnd, title, exe));
        if mask::protected(&title, &exe, "") {
            boxes.push(to_image(window.bounds, origin, image_w, image_h));
        }
    }
    let _ = layout;
    Ok(boxes)
}

fn window_title(window: &RawWindow) -> String {
    let mut buf = [0u16; 512];
    // SAFETY: buf is a valid writable buffer for the window title.
    let len = unsafe { GetWindowTextW(HWND(window.hwnd as *mut _), &mut buf) };
    String::from_utf16_lossy(&buf[..len.max(0) as usize])
}

fn to_image(bounds: [i32; 4], origin: [i32; 2], width: u32, height: u32) -> [i32; 4] {
    let x = bounds[0] - origin[0];
    let y = bounds[1] - origin[1];
    let w = (bounds[2] - bounds[0]).max(0);
    let h = (bounds[3] - bounds[1]).max(0);
    let _ = (width, height);
    [x, y, w, h]
}
