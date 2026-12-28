//! Мышь и клавиатура через SendInput
use std::mem::size_of;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

fn send(list: &[INPUT]) { unsafe { SendInput(list, size_of::<INPUT>() as i32); } }

fn mouse(flags: MOUSE_EVENT_FLAGS, dx: i32, dy: i32, data: i32) -> INPUT {
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}
fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    let ext = matches!(vk, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_LWIN | VK_HOME | VK_END | VK_DELETE);
    let mut f = KEYBD_EVENT_FLAGS(0);
    if up { f |= KEYEVENTF_KEYUP }
    if ext { f |= KEYEVENTF_EXTENDEDKEY }
    let scan = unsafe { MapVirtualKeyW(vk.0 as u32, MAPVK_VK_TO_VSC) } as u16;
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: f, time: 0, dwExtraInfo: 0 } } }
}

pub fn move_by(dx: i32, dy: i32) { if dx != 0 || dy != 0 { send(&[mouse(MOUSEEVENTF_MOVE, dx, dy, 0)]) } }
pub fn wheel(v: i32, h: i32) {
    if v != 0 { send(&[mouse(MOUSEEVENTF_WHEEL, 0, 0, v)]) }
    if h != 0 { send(&[mouse(MOUSEEVENTF_HWHEEL, 0, 0, h)]) }
}

pub fn chord(keys: &[VIRTUAL_KEY]) {
    let mut l: Vec<INPUT> = keys.iter().map(|k| key(*k, false)).collect();
    l.extend(keys.iter().rev().map(|k| key(*k, true)));
    send(&l);
}

pub fn text(s: &str) {
    for u in s.encode_utf16() {
        let mk = |f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0), wScan: u, dwFlags: KEYEVENTF_UNICODE | f, time: 0, dwExtraInfo: 0 } } };
        send(&[mk(KEYBD_EVENT_FLAGS(0)), mk(KEYEVENTF_KEYUP)]);
    }
}

/// Кнопки мыши удерживаются, пока удерживается кнопка геймпада: так работает перетаскивание
pub fn hold(action: &str, down: bool) -> bool {
    let f = match (action, down) {
        ("left", true) => MOUSEEVENTF_LEFTDOWN, ("left", false) => MOUSEEVENTF_LEFTUP,
        ("right", true) => MOUSEEVENTF_RIGHTDOWN, ("right", false) => MOUSEEVENTF_RIGHTUP,
        ("middle", true) => MOUSEEVENTF_MIDDLEDOWN, ("middle", false) => MOUSEEVENTF_MIDDLEUP,
        _ => return false,
    };
    send(&[mouse(f, 0, 0, 0)]);
    true
}

pub fn repeats(a: &str) -> bool { matches!(a, "up" | "down" | "arrowleft" | "arrowright" | "volup" | "voldown" | "backspace") }

pub fn tap(a: &str) {
    let k: &[VIRTUAL_KEY] = match a {
        "enter" => &[VK_RETURN], "esc" => &[VK_ESCAPE], "back" => &[VK_MENU, VK_LEFT], "space" => &[VK_SPACE], "tab" => &[VK_TAB], "backspace" => &[VK_BACK],
        "up" => &[VK_UP], "down" => &[VK_DOWN], "arrowleft" => &[VK_LEFT], "arrowright" => &[VK_RIGHT],
        "start" => &[VK_LWIN], "taskview" => &[VK_LWIN, VK_TAB], "desktop" => &[VK_LWIN, VK_D],
        "nextwin" => &[VK_MENU, VK_ESCAPE], "prevwin" => &[VK_MENU, VK_SHIFT, VK_ESCAPE],
        "nexttab" => &[VK_CONTROL, VK_TAB], "prevtab" => &[VK_CONTROL, VK_SHIFT, VK_TAB], "newtab" => &[VK_CONTROL, VK_T],
        "closewin" => &[VK_MENU, VK_F4], "fullscreen" => &[VK_F11], "copy" => &[VK_CONTROL, VK_C], "paste" => &[VK_CONTROL, VK_V],
        "playpause" => &[VK_MEDIA_PLAY_PAUSE], "medianext" => &[VK_MEDIA_NEXT_TRACK], "mediaprev" => &[VK_MEDIA_PREV_TRACK], "volup" => &[VK_VOLUME_UP], "voldown" => &[VK_VOLUME_DOWN], "mute" => &[VK_VOLUME_MUTE],
        "alt" => &[VK_MENU],
        _ => return,
    };
    chord(k);
}
