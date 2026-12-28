//! Часы, значок записи и короткие сообщения поверх игры. Лёгкое окно без браузера: мышь проходит сквозь него.
use crate::{capture, config, pad, sys};
use std::{sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex}, time::{Duration, Instant}};
use windows::{core::*, Win32::{Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::WindowsAndMessaging::*}};

static MSG: Mutex<Option<(String, Instant)>> = Mutex::new(None);
pub static OFF: AtomicBool = AtomicBool::new(false);
pub fn toast(s: &str) { if let Ok(mut m) = MSG.lock() { *m = Some((crate::i18n::tr(s), Instant::now())) } }

/// Время компьютера или выбранного города
pub fn time() -> String {
    let (h, m) = match config::get("tzOffset").as_i64().filter(|_| config::on("cityTime")) {
        Some(o) => { let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) + o; (s.rem_euclid(86400) / 3600, s.rem_euclid(3600) / 60) }
        None => sys::now_hm(),
    };
    format!("{h:02}:{m:02}")
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe { if m == WM_NCHITTEST { return LRESULT(-1) } DefWindowProcW(h, m, w, l) } }

pub fn run(app: Option<tauri::AppHandle>) {
    unsafe {
        let Ok(inst) = GetModuleHandleW(None) else { return };
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: w!("JoyDockHud"), ..Default::default() };
        RegisterClassW(&wc);
        let Ok(hw) = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("JoyDockHud"), w!("JoyDock HUD"), WS_POPUP, 0, 0, 10, 10, None, None, Some(inst.into()), None) else { return };
        sys::hide_from_capture(hw.0 as isize);
        let mut shown = String::new();
        let mut away: Option<Instant> = None;
        loop {
            let mut m = MSG_::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
            // человек сам перешёл в другое окно или игра закрылась: оверлей уходит вместе с ней
            let (f, ov) = (sys::fg(), pad::OVERLAY.load(Relaxed) != 0);
            if ov && f != 0 && f != pad::UNDER.load(Relaxed) && sys::hwnd_pid(f) != std::process::id() && sys::hwnd_pid(f) != sys::hwnd_pid(pad::UNDER.load(Relaxed)) && !crate::hold() {
                if away.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(900) { away = None; if let Some(a) = &app { crate::close_overlay(a) } }
            } else { away = None }
            let parts = content();
            if parts.is_empty() { if !shown.is_empty() { let _ = ShowWindow(hw, SW_HIDE); shown.clear(); } }
            else {
                let (corner, size, op) = (config::get("hudCorner").as_str().unwrap_or("tl").to_string(), config::num("hudSize"), config::num("hudOpacity"));
                let mon = sys::monitor_of(pad::subject());
                let key = format!("{parts:?}{corner}{size}{op}{:?}", mon.0);
                if key != shown { draw(hw, &parts, &corner, size / 100.0, op / 100.0, mon); let _ = ShowWindow(hw, SW_SHOWNOACTIVATE); shown = key; }
                // игра могла поднять своё окно выше
                let _ = SetWindowPos(hw, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}
use windows::Win32::UI::WindowsAndMessaging::MSG as MSG_;

/// Кусочки строки: текст и цвет
fn content() -> Vec<(String, u32)> {
    let mut v = vec![];
    if OFF.load(Relaxed) || pad::OVERLAY.load(Relaxed) != 0 { return v }
    let h = sys::fg();
    let own = h != 0 && sys::hwnd_pid(h) == std::process::id();
    let when = config::get("hud");
    let game = !own && (pad::runs().iter().any(|r| r.front) || sys::looks_like_game(h));
    if !own && (when == "always" || when == "game" && game) { v.push((time(), 0xffffff)) }
    if let Some(s) = capture::seconds() { v.push(("●".into(), 0xff4d4d)); v.push((format!("{:02}:{:02}", s / 60, s % 60), 0xffffff)) }
    let msg = MSG.lock().ok().and_then(|m| m.clone()).filter(|m| m.1.elapsed() < Duration::from_millis(3200));
    if let Some((t, _)) = msg.filter(|_| h != pad::MAIN.load(Relaxed)) { v.push((t, 0xffd9a0)) }
    v
}

unsafe fn draw(hw: HWND, parts: &[(String, u32)], corner: &str, k: f32, op: f32, mon: HMONITOR) {
    unsafe {
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() { return }
        let r = mi.rcMonitor;
        let px = ((r.bottom - r.top) as f32 * 0.024 * k).max(12.0);
        let (pad_x, gap, hgt, edge) = ((px * 0.7) as i32, (px * 0.5) as i32, (px * 1.75) as i32, (px * 0.7) as i32);
        let dc = CreateCompatibleDC(None);
        let font = CreateFontW(-(px as i32), 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Segoe UI"));
        let old_f = SelectObject(dc, font.into());
        let texts: Vec<(Vec<u16>, i32, u32)> = parts.iter().map(|(t, c)| { let u: Vec<u16> = t.encode_utf16().collect(); let mut s = SIZE::default(); let _ = GetTextExtentPoint32W(dc, &u, &mut s); (u, s.cx, *c) }).collect();
        let w = pad_x * 2 + texts.iter().map(|t| t.1).sum::<i32>() + gap * (texts.len() as i32 - 1);
        let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -hgt, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let Ok(bmp) = CreateDIBSection(None, &bi, DIB_RGB_COLORS, &mut bits, None, 0) else { let _ = DeleteDC(dc); return };
        let old_b = SelectObject(dc, bmp.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0xffffff));
        let (mut x, mut zones) = (pad_x, vec![]);
        for (t, cx, c) in &texts { let _ = TextOutW(dc, x, (hgt - (px * 1.33) as i32) / 2, t); zones.push((x - gap / 2, x + cx + gap / 2, *c)); x += cx + gap }
        let _ = GdiFlush();
        let img = std::slice::from_raw_parts_mut(bits as *mut u8, (w * hgt * 4) as usize);
        let rad = hgt as f32 / 2.0;
        for y in 0..hgt { for x in 0..w {
            let p = &mut img[((y * w + x) * 4) as usize..][..4];
            let cov = p[..3].iter().copied().max().unwrap_or(0) as f32 / 255.0;
            // мягкий край скругления
            let (dx, dy) = ((rad - x as f32 - 0.5).max(x as f32 + 0.5 - (w as f32 - rad)).max(0.0), (y as f32 + 0.5 - rad).abs());
            let edge = (rad - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
            let a = (cov + 0.55 * edge * (1.0 - cov)) * op;
            let c = zones.iter().find(|z| x >= z.0 && x < z.1).map(|z| z.2).unwrap_or(0xffffff);
            for (i, sh) in [0, 8, 16].into_iter().enumerate() { p[i] = ((c >> sh & 255) as f32 * cov * op) as u8 }
            p[3] = (a * 255.0) as u8;
        } }
        let left = if corner.ends_with('r') { r.right - w - edge } else { r.left + edge };
        let top = if corner.starts_with('b') { r.bottom - hgt - edge } else { r.top + edge };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let _ = UpdateLayeredWindow(hw, None, Some(&POINT { x: left, y: top }), Some(&SIZE { cx: w, cy: hgt }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
        SelectObject(dc, old_b); SelectObject(dc, old_f);
        let _ = DeleteObject(bmp.into()); let _ = DeleteObject(font.into()); let _ = DeleteDC(dc);
    }
}
