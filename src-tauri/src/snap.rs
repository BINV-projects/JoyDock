//! Точное наведение: узнаёт, стоит ли курсор на кнопке или ссылке. Тогда курсор замедляется, а на мелкой кнопке встаёт в её центр.
use crate::sys;
use std::{sync::{atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}, Mutex}, time::Duration};
use windows::Win32::{Foundation::{HWND, POINT, RECT}, System::Com::*, UI::{Accessibility::*, WindowsAndMessaging::*}};

/// Время последнего движения стиком: пока курсор стоит, ничего не проверяем
pub static MOVING: AtomicU64 = AtomicU64::new(0);
static OVER: AtomicBool = AtomicBool::new(false);
static RECT_: Mutex<Option<(i32, i32, i32, i32)>> = Mutex::new(None);

pub fn over() -> bool { OVER.load(Relaxed) }
/// Центр мелкой кнопки под курсором
pub fn center(x: i32, y: i32) -> Option<(i32, i32)> { let r = (*RECT_.lock().ok()?)?; middle(r, x, y) }
fn middle((l, t, r, b): (i32, i32, i32, i32), x: i32, y: i32) -> Option<(i32, i32)> { (x >= l && x < r && y >= t && y < b && r - l <= 170 && b - t <= 90).then_some(((l + r) / 2, (t + b) / 2)) }
pub fn cursor() -> (i32, i32) { let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } (p.x, p.y) }
pub fn put(x: i32, y: i32) { unsafe { let _ = SetCursorPos(x, y); } }

fn hand() -> bool {
    unsafe {
        let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
        GetCursorInfo(&mut c).is_ok() && LoadCursorW(None, IDC_HAND).is_ok_and(|h| h == c.hCursor)
    }
}
fn class(h: HWND) -> String { let mut b = [0u16; 64]; let n = unsafe { GetClassNameW(h, &mut b) } as usize; String::from_utf16_lossy(&b[..n]) }

pub fn run() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let ui: Option<IUIAutomation> = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).or_else(|_| CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)).ok();
        // зависшая программа не должна задерживать нас надолго
        if let Some(u) = ui.as_ref().and_then(|u| windows::core::Interface::cast::<IUIAutomation2>(u).ok()) { let _ = u.SetConnectionTimeout(300); let _ = u.SetTransactionTimeout(300); }
        loop {
            if crate::pad::clock().saturating_sub(MOVING.load(Relaxed)) > 400 { OVER.store(false, Relaxed); std::thread::sleep(Duration::from_millis(90)); continue }
            let (x, y) = cursor();
            let (mut on, mut rect) = (hand(), None);
            let top = GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT);
            // браузеры и программы на Chromium от таких вопросов начинают работать медленнее, им хватает формы курсора
            if !on && !top.is_invalid() && sys::hwnd_pid(top.0 as isize) != std::process::id() && !class(top).starts_with("Chrome_WidgetWin") && !class(top).starts_with("Mozilla") {
                if let Some(e) = ui.as_ref().and_then(|u| u.ElementFromPoint(POINT { x, y }).ok()) {
                    let t = e.CurrentControlType().unwrap_or_default();
                    on = [UIA_ButtonControlTypeId, UIA_SplitButtonControlTypeId, UIA_HyperlinkControlTypeId, UIA_MenuItemControlTypeId, UIA_ListItemControlTypeId, UIA_TabItemControlTypeId, UIA_CheckBoxControlTypeId, UIA_RadioButtonControlTypeId, UIA_ComboBoxControlTypeId, UIA_TreeItemControlTypeId].contains(&t);
                    if on { rect = e.CurrentBoundingRectangle().ok().map(|r: RECT| (r.left, r.top, r.right, r.bottom)) }
                }
            }
            OVER.store(on, Relaxed);
            if let Ok(mut r) = RECT_.lock() { *r = rect }
            std::thread::sleep(Duration::from_millis(35));
        }
    }
}

#[cfg(test)]
mod tests { #[test] fn only_small_buttons_pull() { use super::middle; assert_eq!(middle((10, 10, 50, 30), 12, 12), Some((30, 20))); assert_eq!(middle((0, 0, 900, 40), 12, 12), None); assert_eq!(middle((10, 10, 50, 30), 60, 12), None) } }
