//! The number of new connections in a red bubble over the app's taskbar button (Windows'
//! taskbar overlay icon, `ITaskbarList3::SetOverlayIcon`). Elsewhere `set_badge` does nothing.
//!
//! Rune doesn't hand out its window's `HWND`, so the window is found among the process's
//! visible top-level windows by its title, which always starts with the app's name.

#[cfg(windows)]
pub use imp::set_badge;

/// Elsewhere than Windows there's no taskbar badge.
#[cfg(not(windows))]
pub fn set_badge(_count: usize) {}

#[cfg(windows)]
mod imp {
    use std::cell::Cell;

    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateBitmap, CreateCompatibleDC,
        CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CENTER, DT_NOCLIP, DT_SINGLELINE, DT_VCENTER,
        DeleteDC, DeleteObject, DrawTextW, FW_BOLD, GdiFlush, OUT_DEFAULT_PRECIS, SelectObject, SetBkMode, SetTextColor,
        TRANSPARENT,
    };
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx};
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
    use windows::Win32::UI::Shell::{ITaskbarList3, TaskbarList};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateIconIndirect, DestroyIcon, EnumWindows, GetWindowTextW, GetWindowThreadProcessId, HICON, ICONINFO,
        IsWindowVisible, SM_CXSMICON,
    };
    use windows::core::{BOOL, HSTRING, PCWSTR, w};

    use crate::hubs::APP_NAME;

    thread_local! {
        /// The count the badge shows now, once it was set; `None` until then, or after a failure.
        static SHOWN: Cell<Option<usize>> = const { Cell::new(None) };
    }

    /// Show `count` in a bubble on the taskbar button, or nothing when it's 0. Call it from the
    /// UI thread. If the window or its taskbar button isn't there yet, the next call tries again.
    pub fn set_badge(count: usize) {
        if SHOWN.get() == Some(count) {
            return;
        }
        let ok = unsafe { apply(count) }.is_ok();
        SHOWN.set(ok.then_some(count));
    }

    unsafe fn apply(count: usize) -> windows::core::Result<()> {
        unsafe {
            // Already initialized on the UI thread by Rune (S_FALSE, or another mode): fine.
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let hwnd = find_window().ok_or_else(windows::core::Error::empty)?;
            let taskbar: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)?;
            taskbar.HrInit()?;
            if count == 0 {
                return taskbar.SetOverlayIcon(hwnd, HICON::default(), PCWSTR::null());
            }
            let dpi = GetDpiForWindow(hwnd).max(96);
            let size = GetSystemMetricsForDpi(SM_CXSMICON, dpi).max(16);
            let icon = bubble_icon(&label(count), size)?;
            let description = HSTRING::from(format!("{count} new connection{}", if count == 1 { "" } else { "s" }));
            // The taskbar keeps its own copy of the icon.
            let result = taskbar.SetOverlayIcon(hwnd, icon, &description);
            let _ = DestroyIcon(icon);
            result
        }
    }

    fn label(count: usize) -> String {
        if count > 9 { "9+".into() } else { count.to_string() }
    }

    /// The app's main window: a visible top-level window of this process titled with its name.
    unsafe fn find_window() -> Option<HWND> {
        struct Search {
            pid: u32,
            found: Option<HWND>,
        }
        unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
            unsafe {
                let search = &mut *(lparam.0 as *mut Search);
                let mut pid = 0;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if pid != search.pid || !IsWindowVisible(hwnd).as_bool() {
                    return BOOL(1);
                }
                let mut buf = [0u16; 256];
                let n = GetWindowTextW(hwnd, &mut buf).max(0) as usize;
                if String::from_utf16_lossy(&buf[..n]).starts_with(APP_NAME) {
                    search.found = Some(hwnd);
                    return BOOL(0);
                }
                BOOL(1)
            }
        }
        unsafe {
            let mut search = Search { pid: GetCurrentProcessId(), found: None };
            let _ = EnumWindows(Some(visit), LPARAM(&mut search as *mut Search as isize));
            search.found
        }
    }

    /// A `size`-pixel red disc with `text` in white, anti-aliased, as an icon.
    unsafe fn bubble_icon(text: &str, size: i32) -> windows::core::Result<HICON> {
        unsafe {
            let n = size as usize;
            let coverage = text_coverage(text, size)?;
            // Straight (not premultiplied) BGRA, as 32-bit icons take it.
            let (red, white) = ([0x4D_u8, 0x48, 0xE5], [0xFF_u8, 0xFF, 0xFF]);
            let mut pixels = vec![0u8; n * n * 4];
            let r = size as f32 / 2.0;
            for y in 0..n {
                for x in 0..n {
                    let (dx, dy) = (x as f32 + 0.5 - r, y as f32 + 0.5 - r);
                    let disc = (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
                    if disc <= 0.0 {
                        continue;
                    }
                    let t = coverage[y * n + x] as f32 / 255.0;
                    let p = &mut pixels[(y * n + x) * 4..][..4];
                    for c in 0..3 {
                        p[c] = (red[c] as f32 * (1.0 - t) + white[c] as f32 * t).round() as u8;
                    }
                    p[3] = (disc * 255.0).round() as u8;
                }
            }
            let color = CreateBitmap(size, size, 1, 32, Some(pixels.as_ptr().cast()));
            let mask_bits = vec![0u8; n.div_ceil(16) * 2 * n];
            let mask = CreateBitmap(size, size, 1, 1, Some(mask_bits.as_ptr().cast()));
            let info = ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
            let icon = CreateIconIndirect(&info);
            let _ = DeleteObject(color.into());
            let _ = DeleteObject(mask.into());
            icon
        }
    }

    /// Drawn this many times larger, then averaged down, so the text can sit on quarter pixels.
    const SCALE: i32 = 4;

    /// How much each pixel of a `size`-square is covered by `text`, bold (0–255). The text is
    /// centred by its ink, not by its font's line box, whose descent would push digits up.
    unsafe fn text_coverage(text: &str, size: i32) -> windows::core::Result<Vec<u8>> {
        // One digit takes a bit over half the bubble's height; "9+" is a little smaller to fit its width.
        let em = size as f32 * if text.chars().count() == 1 { 0.7 } else { 0.66 };
        let big = unsafe { render(text, em * SCALE as f32, size * SCALE * 2)? };
        let side = (size * SCALE * 2) as usize;
        let n = size as usize;
        let mut coverage = vec![0u8; n * n];
        // The ink's bounding box in the large canvas.
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        for y in 0..side {
            for x in 0..side {
                if big[y * side + x] > 0 {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
                }
            }
        }
        if x0 == usize::MAX {
            return Ok(coverage);
        }
        // Where the small square's top-left lands in the large canvas, the ink's centre on its centre.
        let half = (size * SCALE) as f32 / 2.0;
        let left = ((x0 + x1) as f32 / 2.0 - half).round() as i64;
        let top = ((y0 + y1) as f32 / 2.0 - half).round() as i64;
        let s = SCALE as i64;
        for y in 0..n as i64 {
            for x in 0..n as i64 {
                let mut sum = 0u32;
                for dy in 0..s {
                    for dx in 0..s {
                        let (bx, by) = (left + x * s + dx, top + y * s + dy);
                        if (0..side as i64).contains(&bx) && (0..side as i64).contains(&by) {
                            sum += big[by as usize * side + bx as usize] as u32;
                        }
                    }
                }
                coverage[y as usize * n + x as usize] = (sum / (s * s) as u32) as u8;
            }
        }
        Ok(coverage)
    }

    /// `text` in white bold Segoe UI of `em` pixels, roughly centred on a black `side`-square
    /// canvas: each pixel's coverage (0–255).
    unsafe fn render(text: &str, em: f32, side: i32) -> windows::core::Result<Vec<u8>> {
        unsafe {
            let n = side as usize;
            let dc = CreateCompatibleDC(None);
            let header = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: side,
                biHeight: -side, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            };
            let bmi = BITMAPINFO { bmiHeader: header, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let dib = match CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(b) => b,
                Err(e) => {
                    let _ = DeleteDC(dc);
                    return Err(e);
                }
            };
            let old_bitmap = SelectObject(dc, dib.into());
            let font = CreateFontW(
                -(em.round() as i32),
                0,
                0,
                0,
                FW_BOLD.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                ANTIALIASED_QUALITY,
                0,
                w!("Segoe UI"),
            );
            let old_font = SelectObject(dc, font.into());
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(0x00FF_FFFF));
            let mut rect = RECT { left: 0, top: 0, right: side, bottom: side };
            let mut wide: Vec<u16> = text.encode_utf16().collect();
            DrawTextW(dc, &mut wide, &mut rect, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOCLIP);
            let _ = GdiFlush();
            let pixels = std::slice::from_raw_parts(bits as *const u8, n * n * 4);
            // White on black: any channel is the coverage.
            let coverage = pixels.as_chunks::<4>().0.iter().map(|p| p[1]).collect();
            SelectObject(dc, old_font);
            SelectObject(dc, old_bitmap);
            let _ = DeleteObject(font.into());
            let _ = DeleteObject(dib.into());
            let _ = DeleteDC(dc);
            Ok(coverage)
        }
    }
}
