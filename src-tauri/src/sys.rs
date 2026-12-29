//! Окна, программы, значки, питание, заряд Bluetooth-устройств
use base64::Engine;
use serde_json::{json, Value};
use std::{collections::HashMap, ffi::c_void, fs, os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command};
use windows::{core::*, Win32::{Devices::{DeviceAndDriverInstallation::*, Properties::*}, Foundation::*, Graphics::{Dwm::*, Gdi::*},
    System::{Com::*, Diagnostics::ToolHelp::*, Power::SetSuspendState, SystemInformation::GetTickCount, Threading::*},
    UI::{Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO}, Shell::*, WindowsAndMessaging::*}}};

/// Работа с COM в отдельном потоке
pub fn com<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    std::thread::spawn(move || unsafe {
        let ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let r = f();
        if ok { CoUninitialize() }
        r
    }).join().ok()
}

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

// ---------- процессы и окна ----------
pub fn pid_path(pid: u32) -> Option<PathBuf> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(PathBuf::from(String::from_utf16_lossy(&b[..n as usize])))
    }
}

pub fn processes() -> Vec<u32> {
    let mut v = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(s, &mut e).is_ok() { loop { v.push(e.th32ProcessID); if Process32NextW(s, &mut e).is_err() { break } } }
        let _ = CloseHandle(s);
    }
    v
}

pub fn inside(path: &Path, dir: &Path) -> bool {
    let (p, d) = (path.to_string_lossy().to_lowercase().replace('/', "\\"), dir.to_string_lossy().to_lowercase().replace('/', "\\"));
    let d = d.trim_end_matches('\\');
    !d.is_empty() && p.starts_with(d) && p[d.len()..].starts_with('\\')
}

pub fn fg() -> isize { unsafe { GetForegroundWindow().0 as isize } }
pub fn hwnd_pid(h: isize) -> u32 { let mut p = 0; unsafe { GetWindowThreadProcessId(HWND(h as *mut c_void), Some(&mut p)); } p }

/// Похоже ли активное окно на игру: занимает весь монитор и не является рабочим столом, браузером или плеером
pub fn looks_like_game(h: isize) -> bool {
    if h == 0 { return false }
    let hw = HWND(h as *mut c_void);
    unsafe {
        let mut c = [0u16; 64];
        let n = GetClassNameW(hw, &mut c) as usize;
        if matches!(String::from_utf16_lossy(&c[..n]).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "XamlExplorerHostIslandWindow" | "Windows.UI.Core.CoreWindow" | "ApplicationFrameWindow") { return false }
        let mut r = RECT::default();
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetWindowRect(hw, &mut r).is_err() || !GetMonitorInfoW(MonitorFromWindow(hw, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() { return false }
        let s = m.rcMonitor;
        if r.left > s.left || r.top > s.top || r.right < s.right || r.bottom < s.bottom { return false }
        // развёрнутое окно с заголовком — это обычная программа
        if GetWindowLongW(hw, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 { return false }
    }
    let pid = hwnd_pid(h);
    if pid == std::process::id() { return false }
    let exe = pid_path(pid).and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase())).unwrap_or_default();
    !matches!(exe.as_str(), "explorer.exe" | "chrome.exe" | "msedge.exe" | "firefox.exe" | "opera.exe" | "browser.exe" | "brave.exe" | "vivaldi.exe" | "vlc.exe" | "mpc-hc64.exe" | "mpc-be64.exe" | "potplayermini64.exe" | "mpv.exe"
        | "spotify.exe" | "discord.exe" | "telegram.exe" | "steamwebhelper.exe" | "applicationframehost.exe" | "searchhost.exe" | "startmenuexperiencehost.exe")
}

pub fn focus(h: isize) {
    let hw = HWND(h as *mut c_void);
    unsafe {
        if IsIconic(hw).as_bool() { let _ = ShowWindow(hw, SW_RESTORE); }
        crate::input::tap("alt"); // иначе Windows не отдаёт фокус фоновой программе
        let _ = SetForegroundWindow(hw);
    }
}

unsafe extern "system" fn collect(h: HWND, l: LPARAM) -> BOOL {
    unsafe { (*(l.0 as *mut Vec<isize>)).push(h.0 as isize) };
    true.into()
}

pub fn windows_list() -> Vec<Value> {
    let mut hs: Vec<isize> = vec![];
    unsafe { let _ = EnumWindows(Some(collect), LPARAM(&mut hs as *mut _ as isize)); }
    hs.into_iter().filter_map(|h| unsafe {
        let hw = HWND(h as *mut c_void);
        if !IsWindowVisible(hw).as_bool() || GetWindow(hw, GW_OWNER).map(|o| !o.is_invalid()).unwrap_or(false) { return None }
        if GetWindowLongW(hw, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 { return None }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(hw, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut c_void, 4);
        if cloaked != 0 { return None }
        let mut b = [0u16; 256];
        let n = GetWindowTextW(hw, &mut b) as usize;
        let title = String::from_utf16_lossy(&b[..n]);
        if title.is_empty() || title == "Program Manager" || title == "JoyDock" { return None }
        Some(json!({ "id": h.to_string(), "title": title }))
    }).collect()
}

pub fn close_window(h: isize) { unsafe { let _ = PostMessageW(Some(HWND(h as *mut c_void)), WM_CLOSE, WPARAM(0), LPARAM(0)); } }

pub fn all_windows() -> Vec<isize> { let mut hs = vec![]; unsafe { let _ = EnumWindows(Some(collect), LPARAM(&mut hs as *mut Vec<isize> as isize)); } hs }

/// Видимые окна программ из папки игры
pub fn game_windows(dir: &Path) -> Vec<isize> {
    all_windows().into_iter().filter(|h| unsafe {
        let hw = HWND(*h as *mut c_void);
        IsWindowVisible(hw).as_bool() && GetWindowTextLengthW(hw) > 0 && !GetWindow(hw, GW_OWNER).is_ok_and(|o| !o.is_invalid())
    } && pid_path(hwnd_pid(*h)).is_some_and(|p| inside(&p, dir))).collect()
}
/// Окно открыто и видно (программы вроде Discord при закрытии прячутся в трей)
pub fn alive(h: isize) -> bool { let hw = HWND(h as *mut c_void); unsafe { IsWindow(Some(hw)).as_bool() && IsWindowVisible(hw).as_bool() } }
/// Окно запущено от имени администратора, а мы нет: Windows не пропустит к нему наши нажатия
pub fn stronger(h: isize) -> bool {
    use windows::Win32::{Foundation::{CloseHandle, HANDLE}, Security::*, System::Threading::*};
    unsafe fn admin(p: HANDLE) -> Option<bool> { unsafe {
        let mut t = HANDLE::default(); OpenProcessToken(p, TOKEN_QUERY, &mut t).ok()?;
        let (mut e, mut n) = (TOKEN_ELEVATION::default(), 0);
        let r = GetTokenInformation(t, TokenElevation, Some(&mut e as *mut _ as *mut c_void), size_of::<TOKEN_ELEVATION>() as u32, &mut n); let _ = CloseHandle(t);
        r.ok().map(|_| e.TokenIsElevated != 0)
    } }
    unsafe {
        if admin(GetCurrentProcess()).unwrap_or(true) { return false }
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, hwnd_pid(h)) else { return false };
        let r = admin(p); let _ = CloseHandle(p); r.unwrap_or(true)
    }
}
pub fn iconic(h: isize) -> bool { unsafe { IsIconic(HWND(h as *mut c_void)).as_bool() } }
pub fn hide_window(h: isize) { unsafe { let _ = ShowWindowAsync(HWND(h as *mut c_void), SW_HIDE); } }

// ---------- настоящий полный экран ----------
fn covers(h: isize) -> bool { let (mut r, s) = (RECT::default(), monitor_rect(monitor_of(h))); unsafe { GetWindowRect(HWND(h as *mut c_void), &mut r).is_ok() && r.left <= s.left && r.top <= s.top && r.right >= s.right && r.bottom >= s.bottom } }
/// Просит Windows убрать панель задач с дороги, пока активно это окно
fn mark_fullscreen(h: isize, on: bool) { com(move || unsafe { if let Ok(t) = CoCreateInstance::<_, ITaskbarList2>(&TaskbarList, None, CLSCTX_INPROC_SERVER) { if t.HrInit().is_ok() { let _ = t.MarkFullscreenWindow(HWND(h as *mut c_void), on); } } }); }
/// Окно без рамок ровно по прямоугольнику экрана или его части
pub fn cover(h: isize, r: RECT) {
    unsafe { let _ = SetWindowPos(HWND(h as *mut c_void), Some(HWND_TOP), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED | SWP_SHOWWINDOW); }
    mark_fullscreen(h, true);
}
/// Обои: без рамки, без кнопки на панели задач, сразу под окном JoyDock
pub fn slide_under(h: isize, top: isize, r: RECT) {
    let hw = HWND(h as *mut c_void);
    unsafe {
        SetWindowLongPtrW(hw, GWL_STYLE, (WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN).0 as isize);
        SetWindowLongPtrW(hw, GWL_EXSTYLE, (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE).0 as isize);
        let _ = SetWindowPos(hw, Some(HWND(top as *mut c_void)), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED);
    }
}
static SAVED: std::sync::Mutex<Vec<(isize, isize, WINDOWPLACEMENT, RECT)>> = std::sync::Mutex::new(Vec::new());
/// Растягивает чужое окно на весь экран без рамок, а при повторном вызове возвращает как было
pub fn toggle_fullscreen(h: isize) {
    let hw = HWND(h as *mut c_void);
    let Ok(mut l) = SAVED.lock() else { return };
    l.retain(|x| unsafe { IsWindow(Some(HWND(x.0 as *mut c_void))).as_bool() });
    unsafe {
        if let Some(i) = l.iter().position(|x| x.0 == h) {
            let (_, style, p, o) = l.remove(i);
            SetWindowLongPtrW(hw, GWL_STYLE, style);
            mark_fullscreen(h, false);
            let _ = SetWindowPlacement(hw, &p);
            let full = p.showCmd == SW_SHOWMAXIMIZED.0 as u32;
            let _ = SetWindowPos(hw, None, o.left, o.top, o.right - o.left, o.bottom - o.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | if full { SWP_NOMOVE | SWP_NOSIZE } else { SET_WINDOW_POS_FLAGS(0) });
            return;
        }
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        if GetWindowPlacement(hw, &mut p).is_err() { return }
        let style = GetWindowLongPtrW(hw, GWL_STYLE);
        let (r, mut o) = (monitor_rect(monitor_of(h)), RECT::default());
        let _ = GetWindowRect(hw, &mut o);
        if IsZoomed(hw).as_bool() { let _ = ShowWindow(hw, SW_RESTORE); }
        SetWindowLongPtrW(hw, GWL_STYLE, style & !((WS_CAPTION | WS_THICKFRAME).0 as isize));
        l.push((h, style, p, o));
        cover(h, r);
    }
}
/// Ждёт окно только что открытой программы и разворачивает его. Браузер переводится в полный экран клавишей F11.
pub fn enlarge(before: Vec<isize>, exe: Option<PathBuf>, browser: bool) {
    std::thread::spawn(move || {
        let (mut last, start) = (0, std::time::Instant::now());
        while start.elapsed() < std::time::Duration::from_secs(15) {
            std::thread::sleep(std::time::Duration::from_millis(250));
            let f = fg();
            // чужие окна, открытые раньше, не трогаем
            let ours = f != 0 && hwnd_pid(f) != std::process::id() && !is_shell(f) && alive(f) && (!before.contains(&f) || exe.is_some() && pid_path(hwnd_pid(f)) == exe);
            if !ours { last = 0; continue }
            if last != f { last = f; continue }
            if covers(f) { return }
            unsafe {
                if GetWindowLongW(HWND(f as *mut c_void), GWL_STYLE) as u32 & WS_MAXIMIZEBOX.0 == 0 { return } // диалоги и установщики остаются своего размера
                let _ = ShowWindowAsync(HWND(f as *mut c_void), SW_MAXIMIZE);
            }
            if browser { std::thread::sleep(std::time::Duration::from_millis(1200)); if fg() == f && !covers(f) { crate::input::tap("fullscreen") } }
            return;
        }
    });
}
pub fn minimize(h: isize) { unsafe { let _ = ShowWindowAsync(HWND(h as *mut c_void), SW_MINIMIZE); } }
pub fn kill_inside(dir: &Path) {
    for pid in processes() {
        if !pid_path(pid).is_some_and(|p| inside(&p, dir)) { continue }
        unsafe { if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) { let _ = TerminateProcess(h, 1); let _ = CloseHandle(h); } }
    }
}

/// Ставит окно на место и показывает его поверх всего, не трогая фокус: игра остаётся активной и не сворачивается
pub fn show_quiet(h: isize, x: i32, y: i32, w: i32, ht: i32) {
    let hw = HWND(h as *mut c_void);
    unsafe {
        let e = GetWindowLongPtrW(hw, GWL_EXSTYLE);
        SetWindowLongPtrW(hw, GWL_EXSTYLE, e | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST).0 as isize);
        let _ = SetWindowPos(hw, Some(HWND_TOPMOST), x, y, w, ht, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED);
    }
}

// ---------- пауза игры ----------
fn suspend_call(pid: u32, resume: bool) -> bool {
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SUSPEND_RESUME, false, pid) else { return false };
        let f = GetModuleHandleW(w!("ntdll.dll")).ok().and_then(|m| GetProcAddress(m, if resume { s!("NtResumeProcess") } else { s!("NtSuspendProcess") }));
        let ok = f.is_some_and(|f| std::mem::transmute::<_, unsafe extern "system" fn(HANDLE) -> i32>(f)(p) >= 0);
        let _ = CloseHandle(p);
        ok
    }
}
static FROZEN: std::sync::Mutex<Option<(u32, std::process::Child)>> = std::sync::Mutex::new(None);
/// Замораживает игру. Рядом работает сторож: если JoyDock внезапно закроется, он разбудит её сам.
pub fn freeze(pid: u32) -> bool {
    thaw();
    if pid == 0 || pid == std::process::id() { return false }
    let Some(g) = std::env::current_exe().ok().and_then(|e| Command::new(e).args(["--guard", &pid.to_string()]).stdin(std::process::Stdio::piped()).creation_flags(0x0800_0000).spawn().ok()) else { return false };
    let ok = suspend_call(pid, false);
    if let Ok(mut f) = FROZEN.lock() { *f = Some((pid, g)) }
    if !ok { thaw() }
    ok
}
pub fn thaw() { if let Some((pid, mut g)) = FROZEN.lock().ok().and_then(|mut f| f.take()) { suspend_call(pid, true); drop(g.stdin.take()); let _ = g.wait(); } }
pub fn frozen() -> bool { FROZEN.lock().map(|f| f.is_some()).unwrap_or(false) }
/// Сторож: ждёт, пока закроется канал от JoyDock
pub fn guard(pid: u32) { let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink()); suspend_call(pid, true); }

pub fn no_activate(h: isize) {
    let hw = HWND(h as *mut c_void);
    unsafe {
        let e = GetWindowLongPtrW(hw, GWL_EXSTYLE);
        SetWindowLongPtrW(hw, GWL_EXSTYLE, e | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST).0 as isize);
        let _ = SetWindowPos(hw, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}

pub fn idle_ms() -> u32 {
    let mut l = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe { if GetLastInputInfo(&mut l).as_bool() { GetTickCount().wrapping_sub(l.dwTime) } else { 0 } }
}

// ---------- программы ----------
/// Всё, что есть в меню «Пуск», включая Microsoft Store: виртуальная папка shell:AppsFolder
pub fn apps() -> Vec<Value> {
    com(|| unsafe {
        let mut out = vec![];
        let Ok(folder) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) else { return out };
        let Ok(en) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else { return out };
        loop {
            let mut it = [None];
            let mut n = 0;
            if en.Next(&mut it, Some(&mut n)).is_err() || n == 0 { break }
            let Some(i) = it[0].take() else { break };
            let get = |k| i.GetDisplayName(k).ok().map(|p: PWSTR| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as *const c_void)); s });
            if let (Some(name), Some(id)) = (get(SIGDN_NORMALDISPLAY), get(SIGDN_PARENTRELATIVEPARSING)) {
                let l = name.to_lowercase();
                if id.starts_with("http") || l.starts_with("uninstall") || l.starts_with("удалить ") || l.starts_with("удаление ") || l == "joydock" { continue }
                out.push(json!({ "name": name, "id": id }));
            }
        }
        out
    }).filter(|v| !v.is_empty()).unwrap_or_else(start_menu)
}

/// Запасной путь: ярлыки меню «Пуск» на диске
fn start_menu() -> Vec<Value> {
    fn walk(d: PathBuf, depth: u8, out: &mut Vec<Value>) {
        for f in fs::read_dir(d).into_iter().flatten().flatten() {
            let p = f.path();
            if p.is_dir() { if depth < 4 { walk(p, depth + 1, out) } continue }
            if p.extension().is_none_or(|e| !e.eq_ignore_ascii_case("lnk")) { continue }
            let n = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let l = n.to_lowercase();
            if !l.contains("uninstall") && !l.starts_with("удалить") && l != "joydock" { out.push(json!({ "name": n, "id": p, "file": true })) }
        }
    }
    let mut out = vec![];
    for k in ["ProgramData", "APPDATA"] { if let Some(b) = std::env::var_os(k) { walk(PathBuf::from(b).join(r"Microsoft\Windows\Start Menu\Programs"), 0, &mut out) } }
    out
}

pub fn clipboard() -> Option<String> {
    use windows::Win32::System::{DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard}, Memory::{GlobalLock, GlobalSize, GlobalUnlock}};
    unsafe {
        OpenClipboard(None).ok()?;
        let r = (|| {
            let g = HGLOBAL(GetClipboardData(13).ok()?.0); // CF_UNICODETEXT
            let p = GlobalLock(g) as *const u16;
            if p.is_null() { return None }
            let b = std::slice::from_raw_parts(p, (GlobalSize(g) / 2).min(4096));
            let s = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]);
            let _ = GlobalUnlock(g);
            Some(s)
        })();
        let _ = CloseClipboard();
        r
    }
}

/// Запуск свёрнутым: музыкальная программа не перебивает игру
pub fn open_quiet(target: &str) -> bool {
    let t = wide(target);
    com(move || unsafe { ShellExecuteW(None, w!("open"), PCWSTR(t.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWMINNOACTIVE).0 as isize > 32 }).unwrap_or(false)
}

pub fn shell_open(target: &str, args: &str, dir: &str) -> bool {
    let (t, a, d) = (wide(target), wide(args), wide(dir));
    com(move || unsafe {
        let p = |v: &Vec<u16>| if v.len() > 1 { PCWSTR(v.as_ptr()) } else { PCWSTR::null() };
        ShellExecuteW(None, w!("open"), PCWSTR(t.as_ptr()), p(&a), p(&d), SW_SHOWNORMAL).0 as isize > 32
    }).unwrap_or(false)
}

/// Значок файла или программы из меню «Пуск» как data:-ссылка
pub fn icon(parsing: &str, size: i32) -> Option<String> {
    let name = wide(parsing);
    com(move || unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(name.as_ptr()), None).ok()?;
        let bmp = f.GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?;
        let r = png_of(bmp);
        let _ = DeleteObject(bmp.into());
        r
    })?.map(|b| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b)))
}

unsafe fn png_of(bmp: HBITMAP) -> Option<Vec<u8>> {
    unsafe {
        let mut b = BITMAP::default();
        if GetObjectW(bmp.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as *mut c_void)) == 0 { return None }
        let (w, h) = (b.bmWidth, b.bmHeight.abs());
        let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
        let mut px = vec![0u8; (w * h * 4) as usize];
        let dc = GetDC(None);
        let n = GetDIBits(dc, bmp, 0, h as u32, Some(px.as_mut_ptr() as *mut c_void), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        if n == 0 { return None }
        let opaque = px.chunks_exact(4).all(|p| p[3] == 0);
        for p in px.chunks_exact_mut(4) {
            p.swap(0, 2);
            if opaque { p[3] = 255 } else if p[3] > 0 { let a = p[3] as u32; for c in &mut p[..3] { *c = ((*c as u32 * 255) / a).min(255) as u8 } }
        }
        let mut out = vec![];
        let mut e = png::Encoder::new(&mut out, w as u32, h as u32);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().ok()?.write_image_data(&px).ok()?;
        Some(out)
    }
}

// ---------- система ----------
pub fn power(what: &str) {
    let run = |a: &[&str]| { let _ = Command::new("shutdown.exe").args(a).creation_flags(0x0800_0000).spawn(); };
    match what {
        "off" => run(&["/s", "/t", "0"]),
        "restart" => run(&["/r", "/t", "0"]),
        "sleep" => unsafe { let _ = SetSuspendState(false, false, false); },
        _ => {}
    }
}

pub fn autostart(on: bool) -> std::io::Result<()> {
    use winreg::{enums::*, RegKey};
    let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")?;
    if on { k.set_value("JoyDock", &format!("\"{}\"", std::env::current_exe()?.display())) } else { match k.delete_value("JoyDock") { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e), _ => Ok(()) } }
}

pub fn desktop_wallpaper(path: &str) -> bool {
    let mut p = wide(path);
    unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(p.as_mut_ptr() as *mut c_void), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE).is_ok() }
}

pub fn now_hm() -> (i64, i64) { let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }; (t.wHour as i64, t.wMinute as i64) }
pub fn stamp() -> String { let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }; format!("{} {:02}-{:02}-{:02}", today(), t.wHour, t.wMinute, t.wSecond) }
pub fn monitor_of(h: isize) -> HMONITOR { unsafe { MonitorFromWindow(HWND(h as *mut c_void), MONITOR_DEFAULTTOPRIMARY) } }
pub fn monitor_rect(m: HMONITOR) -> RECT { let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; unsafe { let _ = GetMonitorInfoW(m, &mut i); } i.rcMonitor }
/// Окно видно на экране, но не попадает в скриншоты и видео (Windows 10 2004 и новее)
pub fn hide_from_capture(h: isize) -> bool { unsafe { SetWindowDisplayAffinity(HWND(h as *mut c_void), WINDOW_DISPLAY_AFFINITY(0x11)).is_ok() } }
pub fn title(h: isize) -> String { let mut b = [0u16; 256]; let n = unsafe { GetWindowTextW(HWND(h as *mut c_void), &mut b) } as usize; String::from_utf16_lossy(&b[..n]) }
/// Рабочий стол и панель задач: поверх них оверлей не нужен, открываем сразу JoyDock
pub fn is_shell(h: isize) -> bool { if h == 0 { return true } let mut c = [0u16; 64]; let n = unsafe { GetClassNameW(HWND(h as *mut c_void), &mut c) } as usize; matches!(String::from_utf16_lossy(&c[..n]).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") }

/// Сегодняшняя дата по часам пользователя
/// Час по местному времени
pub fn hour() -> u16 { unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }.wHour }
pub fn today() -> String { let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }; format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay) }

// ---------- заряд Bluetooth ----------
const fn dk(g: u128, pid: u32) -> DEVPROPKEY { DEVPROPKEY { fmtid: GUID::from_u128(g), pid } }
const BATTERY: DEVPROPKEY = dk(0x104EA319_6EE2_4701_BD47_8DDBF425BBE5, 2);
const CONNECTED: DEVPROPKEY = dk(0x83DA6326_97A6_4088_9453_A1923F573B29, 15);
const CONTAINER: DEVPROPKEY = dk(0x8C7ED206_3F8A_4827_B3AB_AE9E1FAEFC6C, 2);
const NAME: DEVPROPKEY = dk(0xB725F130_47EF_101A_A5F1_02608C9EEBAC, 10);

/// Тот же процент, что показывает Windows. Радионаушники со своим USB-приёмником его не сообщают.
pub fn bluetooth() -> Vec<Value> {
    #[derive(Default)]
    struct D { name: String, short: bool, battery: Option<u8>, connected: Option<bool>, audio: bool }
    let mut map: HashMap<Vec<u8>, D> = HashMap::new();
    unsafe {
        let Ok(set) = SetupDiGetClassDevsW(None, PCWSTR::null(), None, DIGCF_ALLCLASSES | DIGCF_PRESENT) else { return vec![] };
        let mut i = 0;
        loop {
            let mut d = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInfo(set, i, &mut d).is_err() { break }
            i += 1;
            let mut idb = [0u16; 512];
            let mut n = 0;
            if SetupDiGetDeviceInstanceIdW(set, &d, Some(&mut idb), Some(&mut n)).is_err() { continue }
            let id = String::from_utf16_lossy(&idb[..(n as usize).saturating_sub(1)]).to_uppercase();
            if !id.starts_with("BTH") { continue }
            let prop = |k: &DEVPROPKEY| {
                let mut b = [0u8; 512];
                let mut ty = DEVPROPTYPE(0);
                let mut len = 0u32;
                SetupDiGetDevicePropertyW(set, &d, k, &mut ty, Some(&mut b), Some(&mut len), 0).ok().map(|_| b[..len as usize].to_vec())
            };
            let Some(c) = prop(&CONTAINER) else { continue };
            let e = map.entry(c).or_default();
            if let Some(b) = prop(&BATTERY).and_then(|b| b.first().copied()).filter(|b| *b <= 100) { e.battery = Some(b) }
            if let Some(b) = prop(&CONNECTED).and_then(|b| b.first().copied()) { e.connected = Some(e.connected.unwrap_or(false) || b != 0) }
            // 110B, 110E, 111E, 1108: аудиопрофили Bluetooth
            if ["{0000110B", "{0000111E", "{00001108"].iter().any(|s| id.contains(s)) { e.audio = true }
            let root = id.contains("\\DEV_");
            if let Some(b) = prop(&NAME) {
                let s: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
                if e.name.is_empty() || (root && !e.short) { e.name = String::from_utf16_lossy(&s); e.short = root }
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    map.into_values().filter(|d| d.battery.is_some() && d.connected != Some(false))
        .map(|d| json!({ "name": d.name.replace(" Hands-Free AG", ""), "percent": d.battery, "audio": d.audio })).collect()
}

pub fn read(p: impl AsRef<Path>) -> Option<String> { fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned()) }

#[cfg(test)]
mod quiet_tests {
    use super::*;
    use std::time::{Duration, Instant};
    fn answers(h: isize) -> bool { unsafe { let mut r = 0usize; SendMessageTimeoutW(HWND(h as *mut c_void), WM_NULL, WPARAM(0), LPARAM(0), SMTO_BLOCK, 700, Some(&mut r)).0 != 0 } }
    /// Окно поверх «игры» не забирает фокус и не сворачивает её; пауза включается, снимается, и сторож будит игру сам
    #[test] fn overlay_keeps_game_in_front_and_pause_is_reversible() {
        let mut g = Command::new("notepad.exe").spawn().unwrap();
        let t = Instant::now();
        while hwnd_pid(fg()) != g.id() && t.elapsed() < Duration::from_secs(15) { std::thread::sleep(Duration::from_millis(100)) }
        let game = fg();
        assert_eq!(hwnd_pid(game), g.id());
        unsafe {
            let w = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("overlay"), WS_POPUP, 0, 0, 10, 10, None, None, None, None).unwrap();
            show_quiet(w.0 as isize, 0, 0, 640, 480);
            std::thread::sleep(Duration::from_millis(400));
            assert!(IsWindowVisible(w).as_bool() && !IsIconic(HWND(game as *mut c_void)).as_bool());
            assert_eq!(fg(), game);
            let _ = DestroyWindow(w);
        }
        // полный экран для чужого окна и возврат как было
        let place = |h: isize| unsafe { let mut r = RECT::default(); let _ = GetWindowRect(HWND(h as *mut c_void), &mut r); (r.left, r.top, r.right, r.bottom) };
        let was = place(game);
        toggle_fullscreen(game); std::thread::sleep(Duration::from_millis(300));
        assert!(covers(game) && looks_like_game(game));
        toggle_fullscreen(game); std::thread::sleep(Duration::from_millis(300));
        assert_eq!(place(game), was);
        // новое окно программы разворачивается само, старое не трогаем
        let mut n = Command::new("notepad.exe").spawn().unwrap();
        enlarge(vec![game], None, false);
        std::thread::sleep(Duration::from_secs(5));
        let other = fg();
        assert_ne!(other, game); { assert!(unsafe { IsZoomed(HWND(other as *mut c_void)).as_bool() }, "{}", title(other)); }
        assert_eq!(place(game), was);
        let _ = n.kill(); let _ = n.wait(); focus(game); std::thread::sleep(Duration::from_millis(500));
        assert!(answers(game));
        assert!(suspend_call(g.id(), false) && !answers(game));
        assert!(suspend_call(g.id(), true) && answers(game));
        if let Ok(e) = std::env::var("JOYDOCK_EXE") {
            let mut s = Command::new(e).args(["--guard", &g.id().to_string()]).stdin(std::process::Stdio::piped()).spawn().unwrap();
            assert!(suspend_call(g.id(), false));
            std::thread::sleep(Duration::from_millis(1500));
            assert!(!answers(game), "сторож разбудил рано");
            drop(s.stdin.take()); let _ = s.wait();
            assert!(answers(game), "сторож не разбудил");
        }
        let _ = g.kill(); let _ = g.wait();
    }
}
