#![recursion_limit = "512"]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod ai;
mod boost;
mod discord;
mod downloads;
mod i18n;
mod audio;
mod capture;
mod config;
mod engine;
mod friends;
mod games;
mod hud;
mod input;
mod library;
mod live;
mod music;
mod pad;
mod play;
mod snap;
mod steam;
mod sys;
mod update;
mod weather;

use serde_json::{json, Map, Value};
use std::{path::PathBuf, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex}, time::{Duration, Instant}};
use tauri::{menu::{Menu, MenuItem}, tray::{TrayIconBuilder, TrayIconEvent}, window::Color, AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};

/// HardwareMediaKeyHandling выключен, чтобы видео из галереи не выдавало себя за музыку.
/// Стандартные аргументы Tauri плюс звук без предварительного нажатия. У всех окон они должны совпадать.
const BROWSER: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,HardwareMediaKeyHandling --autoplay-policy=no-user-gesture-required";
static BOOTED: AtomicBool = AtomicBool::new(false);
static BUILDING: AtomicBool = AtomicBool::new(false);
static APPS: Mutex<Option<(Instant, Vec<Value>)>> = Mutex::new(None);
static GAMES: Mutex<Vec<Value>> = Mutex::new(Vec::new());

// ---------- окна ----------
static PAGE: Mutex<Option<String>> = Mutex::new(None);
fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        if let Ok(h) = w.hwnd() { sys::focus(h.0 as isize) }
        let _ = w.set_focus();
        engine::under();
        return;
    }
    if BUILDING.swap(true, Relaxed) { return }
    let app = app.clone();
    std::thread::spawn(move || {
        let url = if BOOTED.swap(true, Relaxed) { "index.html" } else { "index.html#boot" };
        let glass = engine::wanted(); // сквозь прозрачное окно видны живые обои
        let url = if let Some(p) = PAGE.lock().ok().and_then(|mut p| p.take()) { p } else { url.to_string() };
        match WebviewWindowBuilder::new(&app, "main", WebviewUrl::App(url.into())).title("JoyDock").inner_size(1280.0, 720.0).decorations(false).fullscreen(true).shadow(false).transparent(glass).additional_browser_args(BROWSER).background_color(if glass { Color(0, 0, 0, 0) } else { Color(8, 8, 12, 255) }).build() {
            Ok(w) => { if let Ok(h) = w.hwnd() { pad::MAIN.store(h.0 as isize, Relaxed); sys::focus(h.0 as isize) } if glass { engine::play(&app) } }
            Err(e) => no_webview(&e.to_string()),
        }
        BUILDING.store(false, Relaxed);
    });
}

fn no_webview(e: &str) {
    use windows::{core::PCWSTR, Win32::UI::WindowsAndMessaging::*};
    let t = sys::wide(&format!("Не удалось открыть окно JoyDock. Обычно это значит, что в системе нет компонента Microsoft Edge WebView2 Runtime. Установите его с сайта Microsoft и запустите JoyDock снова.\n\n{e}"));
    unsafe { MessageBoxW(None, PCWSTR(t.as_ptr()), windows::core::w!("JoyDock"), MB_ICONERROR); }
}

/// Центральная кнопка: оверлей поверх игры или программы, а с рабочего стола сразу главное окно
pub fn summon(app: &AppHandle) {
    let web = pad::WEB.load(Relaxed);
    keyboard(app, false);
    if web { return close_web(app) }
    if pad::OVERLAY.load(Relaxed) != 0 { return close_overlay(app) }
    let h = sys::fg();
    if config::on("overlayOn") && !sys::is_shell(h) && h != pad::MAIN.load(Relaxed) { open_overlay(app) } else { go_home(app) }
}

/// Главное окно. Игра уходит в фон, а не закрывается.
fn go_home(app: &AppHandle) {
    let h = pad::subject();
    close_overlay(app);
    sys::thaw();
    if sys::pid_path(sys::hwnd_pid(h)).is_some_and(|p| pad::runs().iter().any(|r| sys::inside(&p, &r.dir))) { sys::minimize(h) }
    show_main(app);
}

/// Оверлей ложится поверх игры и не забирает фокус: иначе полноэкранная игра сворачивается на рабочий стол
fn open_overlay(app: &AppHandle) {
    if BUILDING.swap(true, Relaxed) { return }
    let app = app.clone();
    let under = sys::fg();
    pad::UNDER.store(under, Relaxed);
    std::thread::spawn(move || {
        let r = sys::monitor_rect(sys::monitor_of(under));
        if run_under().is_some_and(|x| config::get("freeze")[&x.id] == true) { sys::freeze(sys::hwnd_pid(under)); }
        let w = WebviewWindowBuilder::new(&app, "overlay", WebviewUrl::App("index.html#overlay".into())).title("JoyDock: оверлей").inner_size(800.0, 600.0).decorations(false).resizable(false).shadow(false).transparent(true).visible(false).focused(false).focusable(false)
            .skip_taskbar(true).always_on_top(true).additional_browser_args(BROWSER).background_color(Color(0, 0, 0, 0)).build();
        match w.map(|w| w.hwnd()) {
            Ok(Ok(h)) => { let h = h.0 as isize; HIDDEN.store(sys::hide_from_capture(h), Relaxed); sys::show_quiet(h, r.left, r.top, r.right - r.left, r.bottom - r.top); pad::OVERLAY.store(h, Relaxed); }
            _ => { sys::thaw(); hud::toast("Оверлей не открылся") }
        }
        BUILDING.store(false, Relaxed);
    });
}
/// Игра, поверх которой открыт оверлей
fn run_under() -> Option<pad::Run> { let p = sys::pid_path(sys::hwnd_pid(pad::subject()))?; pad::runs().into_iter().find(|r| sys::inside(&p, &r.dir)) }
pub fn close_overlay(app: &AppHandle) {
    pad::WEB.store(false, Relaxed);
    if let Some(w) = app.get_webview_window("web") { let _ = w.destroy(); }
    if pad::OVERLAY.swap(0, Relaxed) != 0 { if let Some(w) = app.get_webview_window("overlay") { let _ = w.destroy(); } }
    pad::UNDER.store(0, Relaxed);
    if sys::frozen() {
        // ждём, пока отпустят кнопки, чтобы последнее нажатие не досталось игре
        std::thread::spawn(|| { let t = Instant::now(); while pad::PRESSED.load(Relaxed) && t.elapsed() < Duration::from_millis(1500) { std::thread::sleep(Duration::from_millis(15)) } if pad::OVERLAY.load(Relaxed) == 0 { sys::thaw() } });
    }
}
/// Запускаем музыкальную программу: она может на миг стать активной, оверлей из-за этого не закрываем
static HOLD: Mutex<Option<Instant>> = Mutex::new(None);
pub fn hold() -> bool { SHOOTING.load(Relaxed) || HOLD.lock().ok().and_then(|h| *h).is_some_and(|t| t.elapsed() < Duration::from_secs(9)) }
static HIDDEN: AtomicBool = AtomicBool::new(false);
static SHOOTING: AtomicBool = AtomicBool::new(false);

/// На старых Windows оверлей не умеет прятаться от съёмки, тогда на миг убираем его сами
fn shot_now(app: &AppHandle) -> Result<String, String> {
    let w = if HIDDEN.load(Relaxed) { None } else { app.get_webview_window("overlay") };
    if let Some(w) = &w { SHOOTING.store(true, Relaxed); let _ = w.hide(); std::thread::sleep(Duration::from_millis(220)); }
    let r = capture::shot(app);
    if let Some(Ok(h)) = w.as_ref().map(|w| w.hwnd()) { sys::no_activate(h.0 as isize); }
    SHOOTING.store(false, Relaxed);
    r
}
pub fn shot_async(app: &AppHandle) { let app = app.clone(); std::thread::spawn(move || shot_now(&app)); }

// ---------- встроенный браузер: отдельное окно поверх оверлея, доступа к командам JoyDock у сайтов нет ----------
pub fn close_web(app: &AppHandle) {
    pad::WEB.store(false, Relaxed);
    keyboard(app, false);
    if let Some(w) = app.get_webview_window("web") { let _ = w.destroy(); }
    let _ = app.emit_to("overlay", "web", json!({ "open": false }));
}
pub fn web_back(app: &AppHandle) { if let Some(w) = app.get_webview_window("web") { let _ = w.eval("history.back()"); } }

/// Команда самому движку страницы. Нажатия получаются настоящими и не требуют фокуса.
fn devtools(w: &tauri::WebviewWindow, method: &'static str, args: Value) {
    let _ = w.with_webview(move |p| unsafe {
        let (m, a) = (sys::wide(method), sys::wide(&args.to_string()));
        if let Ok(c) = p.controller().CoreWebView2() { let _ = c.CallDevToolsProtocolMethod(wv_core::PCWSTR(m.as_ptr()), wv_core::PCWSTR(a.as_ptr()), None); }
    });
}
static CURSOR: Mutex<(f32, f32)> = Mutex::new((400.0, 300.0));
pub fn web_pad(app: &AppHandle, dx: f32, dy: f32, wx: f32, wy: f32, down: bool, up: bool) {
    let Some(w) = app.get_webview_window("web") else { return };
    let (Ok(s), Ok(k)) = (w.inner_size(), w.scale_factor()) else { return };
    let (x, y) = { let Ok(mut c) = CURSOR.lock() else { return }; c.0 = (c.0 + dx).clamp(0.0, s.width as f32 / k as f32 - 2.0); c.1 = (c.1 + dy).clamp(0.0, s.height as f32 / k as f32 - 2.0); *c };
    let ev = |t: &str, more: Value| { let mut v = json!({ "type": t, "x": x, "y": y }); if let (Some(a), Some(b)) = (v.as_object_mut(), more.as_object()) { a.extend(b.clone()) } devtools(&w, "Input.dispatchMouseEvent", v) };
    if dx != 0.0 || dy != 0.0 || down || up { let _ = w.eval(format!("window.__jd&&__jd({x:.0},{y:.0},{})", down)); ev("mouseMoved", json!({})); }
    if wx != 0.0 || wy != 0.0 { ev("mouseWheel", json!({ "deltaX": wx, "deltaY": wy })) }
    if down { ev("mousePressed", json!({ "button": "left", "buttons": 1, "clickCount": 1 })) }
    if up { ev("mouseReleased", json!({ "button": "left", "clickCount": 1 })) }
}
/// Кружок-курсор на странице
const POINTER: &str = r#"(()=>{let d;window.__jd=(x,y,p)=>{if(!d||!d.isConnected){d=document.createElement('div');d.style.cssText='position:fixed;z-index:2147483647;left:0;top:0;width:26px;height:26px;margin:-13px 0 0 -13px;border-radius:50%;border:3px solid #fff;background:rgba(37,99,235,.55);box-shadow:0 0 0 2px rgba(0,0,0,.45);pointer-events:none;box-sizing:border-box';(document.fullscreenElement||document.documentElement).appendChild(d)}d.style.transform=`translate(${x}px,${y}px) scale(${p?.75:1})`}})()"#;
fn web_ok(u: &tauri::Url) -> bool { matches!(u.scheme(), "http" | "https" | "about" | "blob" | "data") && !matches!(u.host_str(), Some("tauri.localhost" | "asset.localhost" | "ipc.localhost")) }

pub fn keyboard(app: &AppHandle, open: bool) {
    if !open {
        pad::KEYBOARD.store(false, Relaxed);
        if let Some(w) = app.get_webview_window("keyboard") { let _ = w.destroy(); }
        return;
    }
    if pad::KEYBOARD.swap(true, Relaxed) { return }
    let app = app.clone();
    std::thread::spawn(move || {
        let Some((x, y, w, h)) = app.primary_monitor().ok().flatten().map(|m| { let (s, p, k) = (m.size(), m.position(), m.scale_factor()); (p.x as f64 / k, p.y as f64 / k, s.width as f64 / k, s.height as f64 / k) }) else { pad::KEYBOARD.store(false, Relaxed); return };
        let kh = 392.0f64.min(h * 0.55);
        let r = WebviewWindowBuilder::new(&app, "keyboard", WebviewUrl::App("keyboard.html".into())).title("JoyDock: клавиатура").inner_size(w, kh).position(x, y + h - kh)
            .decorations(false).resizable(false).skip_taskbar(true).always_on_top(true).focused(false).visible(false).additional_browser_args(BROWSER).background_color(Color(8, 8, 12, 255)).build();
        match r { Ok(w) => if let Ok(h) = w.hwnd() { sys::no_activate(h.0 as isize) }, Err(_) => pad::KEYBOARD.store(false, Relaxed) }
    });
}

// ---------- команды интерфейса ----------
#[tauri::command] fn settings() -> Value { config::all() }
#[tauri::command] fn lang() -> &'static str { i18n::lang() }
#[tauri::command(async)] fn ai_state() -> Value { ai::state() }
#[tauri::command(async)] fn ai_ask(messages: Vec<Value>) -> Result<Option<String>, String> { ai::ask(&messages) }
#[tauri::command(async)] fn ai_key(set: bool) -> Result<(), String> { if set { ai::save_key(&sys::clipboard().unwrap_or_default()).map(|_| ()) } else { ai::drop_key(); Ok(()) } }
#[tauri::command(async)] fn ai_check() -> Result<(), String> { ai::check() }
#[tauri::command(async)] fn ai_models() -> Result<Vec<String>, String> { ai::models() }
#[tauri::command(async)] fn ai_model(id: String) { ai::set_model(&id) }
#[tauri::command(async)] fn ai_site(app: AppHandle) -> bool { let Some(u) = ai::site() else { return false }; close_overlay(&app); sys::shell_open(u, "", "") }
#[tauri::command] fn gifts() -> Vec<Value> { ai::gifts() }
#[tauri::command(async)] fn open_gift(app: AppHandle, i: usize) -> bool { let Some(u) = ai::gifts().get(i).and_then(|g| g["url"].as_str().map(String::from)) else { return false }; close_overlay(&app); sys::shell_open(&u, "", "") }
#[tauri::command(async)] fn set_settings(app: AppHandle, patch: Map<String, Value>) -> Result<(), String> {
    if let Some(on) = patch.get("autostart").and_then(|v| v.as_bool()) { sys::autostart(on).map_err(|e| format!("Не удалось изменить автозапуск: {e}"))? }
    config::patch(&patch);
    if patch.contains_key("padOff") || patch.contains_key("play") || patch.contains_key("playOn") { pad::RECHECK.store(true, Relaxed) }
    if patch.contains_key("musicVol") { music::volume() }
    for k in ["wallFile", "introFile", "restFile", "menuFile"] { if let Some(p) = patch.get(k).and_then(|v| v.as_str()) { allow(&app, p) } }
    Ok(())
}
fn allow(app: &AppHandle, p: &str) { if !p.is_empty() { let _ = app.asset_protocol_scope().allow_file(p); } }

#[tauri::command(async)] fn games(app: AppHandle) -> Vec<Value> {
    let v = games::list();
    for g in &v { if let Some(c) = g["cover"].as_str().filter(|c| !c.starts_with("https://")) { allow(&app, c) } }
    if let Ok(mut g) = GAMES.lock() { *g = v.clone() }
    v
}
#[tauri::command(async)] fn launch_game(app: AppHandle, id: String) -> Result<(), String> {
    let g = GAMES.lock().map_err(|e| e.to_string())?.iter().find(|g| g["id"] == id.as_str()).cloned().ok_or("Игра не найдена")?;
    if g["installed"] == false {
        // установкой занимается сам магазин: он спросит папку и покажет размер
        if !games::launch(&g) { return Err("Программа магазина не установлена".into()) }
        if let Some(w) = app.get_webview_window("main") { let _ = w.minimize(); }
        return Ok(());
    }
    // уже запущена: просто возвращаемся в неё
    if pad::runs().iter().any(|r| r.id == id && r.seen) { return resume_game(app, id) }
    if let Ok(mut r) = pad::RUNS.lock() { r.retain(|r| r.id != id) }
    if !games::launch(&g) { return Err("Windows не смогла запустить игру".into()) }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let mut r = Map::new(); r.insert(id, now.into());
    let mut p = Map::new(); p.insert("recent".into(), Value::Object(r)); config::patch(&p);
    if let Ok(mut r) = pad::RUNS.lock() { r.push(run_of(&g)) }
    // интерфейс закрывается целиком, чтобы не занимать память во время игры
    std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(2500)); hide(&app) });
    Ok(())
}
fn hide(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    if config::on("light") { pad::MAIN.store(0, Relaxed); let _ = w.destroy(); } else { let _ = w.minimize(); }
}

#[tauri::command(async)] fn apps() -> Vec<Value> { cached_apps() }
/// Список готовится заранее при запуске, поэтому экран открывается сразу
fn cached_apps() -> Vec<Value> {
    let Ok(mut c) = APPS.lock() else { return sys::apps() };
    if let Some((t, v)) = c.as_ref() { if t.elapsed() < Duration::from_secs(90) { return v.clone() } }
    let v = sys::apps();
    *c = Some((Instant::now(), v.clone()));
    v
}
#[tauri::command(async)] fn icon(id: String, file: bool, size: Option<i32>) -> Option<String> { sys::icon(&if file { id } else { format!("shell:AppsFolder\\{id}") }, size.unwrap_or(64).clamp(16, 256)) }
#[tauri::command(async)] fn open_app(app: AppHandle, id: String, file: bool) -> Result<(), String> {
    let before = sys::all_windows();
    let ok = if file { let d = PathBuf::from(&id); sys::shell_open(&id, "", &d.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()) } else { sys::shell_open(&format!("shell:AppsFolder\\{id}"), "", "") };
    if !ok { return Err("Windows не смогла открыть программу".into()) }
    if config::on("bigApps") { let web = games::browsers().iter().any(|b| b["id"] == id.as_str()); sys::enlarge(before, file.then(|| PathBuf::from(&id)), web) }
    if let Some(w) = app.get_webview_window("main") { let _ = w.minimize(); }
    Ok(())
}
#[tauri::command(async)] fn windows() -> Vec<Value> { sys::windows_list() }
#[tauri::command(async)] fn focus_window(app: AppHandle, id: String) { if let Ok(h) = id.parse() { if let Some(w) = app.get_webview_window("main") { let _ = w.minimize(); } sys::focus(h) } }
#[tauri::command(async)] fn close_window(id: String) { if let Ok(h) = id.parse() { sys::close_window(h) } }
#[tauri::command] fn to_desktop(app: AppHandle) { if let Some(w) = app.get_webview_window("main") { let _ = w.minimize(); } }
#[tauri::command(async)] fn quit(app: AppHandle) { engine::stop(); boost::off(); sys::thaw(); capture::stop(true); app.exit(0) }
#[tauri::command(async)] fn power(what: String) { sys::power(&what) }
#[tauri::command(async)] fn windows_settings(page: String) -> bool { page.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && sys::shell_open(&format!("ms-settings:{page}"), "", "") }

#[tauri::command(async)] fn mixer() -> Value { audio::state() }
#[tauri::command(async)] fn set_volume(target: String, volume: Option<f32>, muted: Option<bool>) { audio::set(target, volume, muted) }
#[tauri::command(async)] fn set_output(id: String) -> Result<(), String> { if audio::set_output(id) { Ok(()) } else { Err("Не удалось переключить устройство".into()) } }

#[tauri::command(async)] fn devices() -> Value {
    let pads = pad::pads();
    let bt: Vec<Value> = sys::bluetooth().into_iter().filter(|d| !pads.iter().any(|p| { let n = d["name"].as_str().unwrap_or("?").to_lowercase(); p["name"].as_str().unwrap_or("").to_lowercase() == n || n.contains("controller") })).collect();
    json!({ "pads": pads, "bluetooth": bt })
}
#[tauri::command] fn rumble(low: f32, high: f32, ms: u32) { pad::send(pad::Cmd::Rumble { low, high, ms: ms.min(3000) }) }
#[tauri::command] fn gyro_calibrate() { pad::send(pad::Cmd::Calibrate) }
#[tauri::command] fn pad_test(on: bool) { pad::TEST.store(on, Relaxed) }
#[tauri::command] fn add_mapping(mapping: String) {
    let mut l = config::get("padMappings").as_array().cloned().unwrap_or_default();
    l.push(mapping.clone().into());
    let mut p = Map::new(); p.insert("padMappings".into(), l.into()); config::patch(&p);
    pad::send(pad::Cmd::Mapping(mapping));
}
#[tauri::command(async)] fn idle() -> Value {
    let p = (pad::clock().saturating_sub(pad::LAST_USE.load(Relaxed))).min(u32::MAX as u64) as u32;
    json!({ "ms": sys::idle_ms().min(p), "playing": audio::playing() })
}

#[tauri::command(async)] fn type_text(app: AppHandle, text: String) { match app.get_webview_window("web") { Some(w) => devtools(&w, "Input.insertText", json!({ "text": text })), None => input::text(&text) } }
#[tauri::command(async)] fn press(app: AppHandle, key: String) {
    let Some((name, code)) = [("backspace", ("Backspace", 8)), ("enter", ("Enter", 13)), ("tab", ("Tab", 9)), ("esc", ("Escape", 27)), ("arrowleft", ("ArrowLeft", 37)), ("arrowright", ("ArrowRight", 39))].into_iter().find(|k| k.0 == key).map(|k| k.1) else { return };
    let Some(w) = app.get_webview_window("web") else { return input::tap(&key) };
    let v = |t: &str| json!({ "type": t, "key": name, "code": name, "windowsVirtualKeyCode": code, "nativeVirtualKeyCode": code });
    let mut d = v("keyDown");
    if name == "Enter" { d["text"] = "\r".into() }
    devtools(&w, "Input.dispatchKeyEvent", d);
    devtools(&w, "Input.dispatchKeyEvent", v("keyUp"));
}
#[tauri::command] fn close_keyboard(app: AppHandle) { keyboard(&app, false) }

#[tauri::command(async)] fn running() -> Vec<Value> { pad::runs().into_iter().filter(|r| r.seen).map(|r| json!({ "id": r.id, "name": r.name, "minutes": r.secs / 60 })).collect() }
fn run_dir(id: &str) -> Result<PathBuf, String> { pad::runs().into_iter().find(|r| r.id == id && !r.dir.as_os_str().is_empty()).map(|r| r.dir).ok_or_else(|| "Игра уже закрыта".into()) }
#[tauri::command(async)] fn resume_game(app: AppHandle, id: String) -> Result<(), String> {
    let w = *sys::game_windows(&run_dir(&id)?).first().ok_or("Окно игры не найдено. Возможно, она ещё загружается")?;
    sys::focus(w);
    std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(900)); hide(&app) });
    Ok(())
}
/// Сначала вежливая просьба закрыться, как крестик в углу окна. Принудительно только с отдельного согласия.
#[tauri::command(async)] fn close_game(id: String, force: bool) -> Result<(), String> {
    let d = run_dir(&id)?;
    sys::thaw(); // замороженная игра не сможет закрыться
    if force { sys::kill_inside(&d) } else { for w in sys::game_windows(&d) { sys::close_window(w) } }
    Ok(())
}
#[tauri::command(async)] fn screenshot(app: AppHandle) -> Result<String, String> { shot_now(&app) }
#[tauri::command(async)] fn record(app: AppHandle) { capture::toggle(&app) }
#[tauri::command] fn rec_state() -> Option<u64> { capture::seconds() }
#[tauri::command(async)] fn gallery(app: AppHandle) -> Vec<Value> { let v = capture::list(); for x in &v { if let Some(p) = x["path"].as_str() { allow(&app, p) } } v }
#[tauri::command(async)] fn gallery_delete(path: String) -> Result<(), String> { if capture::recycle(&PathBuf::from(path)) { Ok(()) } else { Err("Не удалось удалить файл".into()) } }
#[tauri::command(async)] fn gallery_show(path: String) -> bool { let p = PathBuf::from(path); capture::ours(&p) && sys::shell_open("explorer.exe", &format!("/select,\"{}\"", p.display()), "") }

#[tauri::command(async)] fn overlay_info() -> Value {
    let h = pad::subject();
    let p = sys::pid_path(sys::hwnd_pid(h));
    let g = p.as_ref().and_then(|p| pad::runs().into_iter().find(|r| sys::inside(p, &r.dir)));
    let exe = pad::exe_name(h);
    json!({ "frozen": sys::frozen(), "ownPad": pad::own_pad(&exe), "exe": exe, "game": g.map(|r| json!({ "id": r.id, "name": r.name, "minutes": r.secs / 60 })), "title": sys::title(h) })
}
#[tauri::command(async)] fn overlay_close(app: AppHandle) { close_overlay(&app) }
#[tauri::command(async)] fn overlay_home(app: AppHandle) { go_home(&app) }
#[tauri::command(async)] fn overlay_exit(app: AppHandle) {
    // закрываем игру или программу и возвращаемся в JoyDock, как только её окна исчезнут
    let (h, run) = (pad::subject(), run_under());
    close_overlay(&app);
    sys::thaw();
    let open = move || match &run { Some(r) => sys::game_windows(&r.dir), None => if sys::alive(h) { vec![h] } else { vec![] } };
    for w in open() { sys::close_window(w) }
    std::thread::spawn(move || {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(12) { std::thread::sleep(Duration::from_millis(150)); if open().is_empty() { return show_main(&app) } }
        hud::toast("Программа не закрылась. Возможно, она ждёт вашего ответа");
    });
}
#[tauri::command(async)] fn overlay_full(app: AppHandle) { let h = pad::subject(); close_overlay(&app); sys::toggle_fullscreen(h) }
#[tauri::command(async)] fn remake(app: AppHandle, page: String) {
    // прозрачность окна задаётся один раз при создании, поэтому для живых обоев окно открывается заново
    if !page.chars().all(|c| c.is_ascii_alphanumeric()) { return }
    if let Ok(mut p) = PAGE.lock() { *p = Some(format!("index.html#{page}")) }
    pad::MAIN.store(0, Relaxed);
    if let Some(w) = app.get_webview_window("main") { let _ = w.destroy(); }
    std::thread::sleep(Duration::from_millis(250));
    show_main(&app);
}
#[tauri::command(async)] fn we_play(app: AppHandle) { engine::play(&app) }
#[tauri::command(async)] fn open_discord(app: AppHandle) -> bool { let ok = sys::shell_open("https://discord.gg/tZ6eFv23Uf", "", ""); if ok { if let Some(w) = app.get_webview_window("main") { let _ = w.minimize(); } } ok }

/// Прямоугольник задаёт сама страница оверлея, в долях экрана
#[tauri::command(async)] fn web_open(app: AppHandle, url: String, x: f64, y: f64, w: f64, h: f64) -> Result<(), String> {
    let u: tauri::Url = url.parse().map_err(|_| "Непонятный адрес")?;
    if !web_ok(&u) { return Err("Такой адрес открыть нельзя".into()) }
    if let Some(v) = app.get_webview_window("web") { v.navigate(u).map_err(|e| e.to_string())?; return Ok(()) }
    let ov = app.get_webview_window("overlay").ok_or("Оверлей закрыт")?;
    let (p, s) = (ov.outer_position().map_err(|e| e.to_string())?, ov.outer_size().map_err(|e| e.to_string())?);
    let (px, py, pw, ph) = (p.x + (s.width as f64 * x) as i32, p.y + (s.height as f64 * y) as i32, (s.width as f64 * w) as u32, (s.height as f64 * h) as u32);
    let (a, b) = (app.clone(), app.clone());
    let v = WebviewWindowBuilder::new(&app, "web", WebviewUrl::External(u)).title("JoyDock: браузер").decorations(false).resizable(false).shadow(false).skip_taskbar(true).always_on_top(true).visible(false).focused(false).focusable(false).inner_size(400.0, 300.0).initialization_script(POINTER)
        .additional_browser_args(BROWSER).background_color(Color(255, 255, 255, 255)).owner(&ov).map_err(|e| e.to_string())?
        .on_navigation(web_ok)
        // ссылки «в новой вкладке» открываются здесь же
        .on_new_window(move |u, _| { if web_ok(&u) { let a = a.clone(); std::thread::spawn(move || { if let Some(w) = a.get_webview_window("web") { let _ = w.navigate(u); } }); } tauri::webview::NewWindowResponse::Deny })
        .on_page_load(move |_, e| { let _ = b.emit_to("overlay", "web", json!({ "open": true, "url": e.url().as_str(), "loading": matches!(e.event(), tauri::webview::PageLoadEvent::Started) })); })
        .build().map_err(|e| e.to_string())?;
    if let Ok(h) = v.hwnd() { sys::hide_from_capture(h.0 as isize); sys::show_quiet(h.0 as isize, px, py, pw as i32, ph as i32) }
    // страница считает себя активной, хотя фокус остаётся у игры
    devtools(&v, "Emulation.setFocusEmulationEnabled", json!({ "enabled": true }));
    let k = v.scale_factor().unwrap_or(1.0) as f32;
    if let Ok(mut c) = CURSOR.lock() { *c = (pw as f32 / k / 2.0, ph as f32 / k / 2.0) }
    pad::WEB.store(true, Relaxed);
    Ok(())
}
#[tauri::command(async)] fn web_do(app: AppHandle, what: String) {
    let Some(w) = app.get_webview_window("web") else { return };
    match what.as_str() { "back" => { let _ = w.eval("history.back()"); } "reload" => { let _ = w.reload(); } _ => close_web(&app) }
}

#[tauri::command(async)] fn steam_time() -> Value { library::steam_time() }
#[tauri::command(async)] fn year_ach(from: i64, to: i64) -> Value { steam::year(from, to) }
#[tauri::command(async)] fn friends(app: AppHandle) -> Value { let v = friends::list(); for f in v["list"].as_array().into_iter().flatten() { allow(&app, f["pic"].as_str().unwrap_or("")) } v }
#[tauri::command(async)] fn friend_open(which: String, id: String) -> bool { friends::open(&which, &id) }
#[tauri::command(async)] fn steam_ach(app: String) -> Value { steam::achievements(&app) }
#[tauri::command(async)] fn music_list() -> Vec<Value> { music::list() }
#[tauri::command(async)] fn music_play(path: String) -> Result<(), String> { music::play(path) }
#[tauri::command(async)] fn music_stop() { music::stop() }
#[tauri::command(async)] fn weather() -> Result<Value, String> { weather::now() }
#[tauri::command(async)] fn city_search(name: String, country: String) -> Result<Vec<Value>, String> { weather::cities(&name, &country) }

#[tauri::command(async)] fn browsers() -> Vec<Value> { games::browsers() }
#[tauri::command] fn pad_arcade(on: bool) { pad::ARCADE.store(on, Relaxed) }
#[tauri::command] fn ext_learn(slot: isize) { pad::LEARN.store(slot, Relaxed) }
#[tauri::command(async)] fn play_info(id: String) -> Value {
    let known = GAMES.lock().ok().and_then(|g| g.iter().find(|g| g["id"] == id.as_str()).and_then(|g| g["dir"].as_str().map(PathBuf::from)));
    let dir = known.or_else(|| pad::runs().into_iter().find(|r| r.id == id).map(|r| r.dir)).unwrap_or_default();
    play::info(&id, &dir)
}
#[tauri::command(async)] fn discord_state() -> Value { discord::state() }
#[tauri::command] fn discord_login(on: bool) { if on { discord::login() } else { discord::logout() } }
#[tauri::command(async)] fn discord_paste() -> Result<(), String> { discord::paste() }
#[tauri::command(async)] fn discord_portal() -> bool { sys::shell_open("https://discord.com/developers/applications", "", "") }
#[tauri::command(async)] fn downloads(app: AppHandle) -> Vec<Value> { let v = downloads::list(); for d in &v { if let Some(p) = d["art"].as_str().filter(|p| !p.starts_with("https://")) { allow(&app, p) } } v }
#[tauri::command(async)] fn media(known: String) -> Value { live::media(known) }
#[tauri::command(async)] fn media_key(key: String) { live::control(&key) }
#[tauri::command(async)] fn music_app(app: AppHandle, id: String, file: bool) -> Result<(), String> {
    if live::play_app(&id) { return Ok(()) }
    if let Ok(mut h) = HOLD.lock() { *h = Some(Instant::now()) }
    let under = pad::UNDER.load(Relaxed);
    if !sys::open_quiet(&if file { id.clone() } else { format!("shell:AppsFolder\\{id}") }) { return Err("Windows не смогла открыть программу".into()) }
    std::thread::spawn(move || for i in 0..14 {
        std::thread::sleep(Duration::from_millis(600));
        // программа всё-таки вышла вперёд: возвращаем игру или JoyDock
        let f = sys::fg();
        if i > 1 && f != 0 && f != under && sys::hwnd_pid(f) != std::process::id() && !sys::is_shell(f) { sys::minimize(f); if under != 0 { sys::focus(under) } else { show_main(&app) } }
        if live::play_app(&id) { break }
    });
    Ok(())
}
#[tauri::command(async)] fn set_freeze(on: bool) -> Result<(), String> {
    let r = run_under().ok_or("Сейчас открыта не игра")?;
    if let Value::Object(p) = json!({ "freeze": { r.id: on } }) { config::patch(&p) }
    if !on { sys::thaw(); return Ok(()) }
    if sys::freeze(sys::hwnd_pid(pad::UNDER.load(Relaxed))) { Ok(()) } else { Err("Эта игра не разрешает ставить себя на паузу".into()) }
}
#[tauri::command(async)] fn dir_ok(path: String) -> bool { capture::writable(&path) }
#[tauri::command(async)] fn dirs() -> Value { json!({ "shot": capture::folder(false), "video": capture::folder(true), "music": music::folder() }) }
#[tauri::command(async)] fn party_info(app: AppHandle, ids: Vec<String>) -> Map<String, Value> { let k = live::party_known(); live::party_fetch(app, ids); k }
#[tauri::command(async)] fn open_store(app: AppHandle, which: String) -> Result<(), String> {
    let u = match which.as_str() { "steam" => "steam://store", "downloads" => "steam://open/downloads", "epic" => "com.epicgames.launcher://store", "gog" => "https://www.gog.com/", "ms" => "ms-windows-store://home", _ => return Err("Неизвестный магазин".into()) };
    if !sys::shell_open(u, "", "") { return Err("Программа магазина не установлена".into()) }
    if let Some(w) = app.get_webview_window("main") { let _ = w.minimize(); }
    Ok(())
}
#[tauri::command(async)] fn web_search(app: AppHandle, q: String) -> bool {
    let ok = sys::shell_open(&format!("https://www.google.com/search?q={}", weather::encode(&q)), "", "");
    if ok { if let Some(w) = app.get_webview_window("main") { let _ = w.minimize(); } }
    ok
}

#[tauri::command] fn update_state() -> Value { update::state() }
#[tauri::command(async)] fn update_check(app: AppHandle) -> Value { update::check(&app) }
#[tauri::command(async)] fn update_install(app: AppHandle) -> Result<(), String> { update::install(&app) }

#[tauri::command(async)] fn wallpapers(app: AppHandle) -> Value {
    let v = games::wallpapers();
    for i in v["items"].as_array().into_iter().flatten() { for k in ["preview", "video"] { if let Some(p) = i[k].as_str() { allow(&app, p) } } }
    v
}
#[tauri::command(async)] fn wallpaper_engine(project: String) -> Result<(), String> {
    let v = games::wallpapers();
    let exe = v["exe"].as_str().ok_or("Wallpaper Engine не установлен")?;
    if !v["items"].as_array().is_some_and(|a| a.iter().any(|i| i["project"] == project.as_str())) { return Err("Обои не найдены".into()) }
    std::process::Command::new(exe).args(["-control", "openWallpaper", "-file", &project]).spawn().map(|_| ()).map_err(|e| e.to_string())
}
#[tauri::command(async)] fn desktop_wallpaper(path: String) -> Result<(), String> { if sys::desktop_wallpaper(&path) { Ok(()) } else { Err("Windows не приняла картинку".into()) } }

/// YouTube и Twitch открываются отдельными окнами без доступа к командам JoyDock
#[tauri::command(async)] fn open_video(app: AppHandle, which: String) -> Result<(), String> {
    for l in ["video-youtube", "video-twitch"] { if let Some(w) = app.get_webview_window(l) { let _ = w.destroy(); } }
    if which == "close" { return Ok(()) }
    let m = app.primary_monitor().ok().flatten().ok_or("Экран не найден")?;
    let (k, s, p) = (m.scale_factor(), m.size(), m.position());
    let mut last = 0;
    let both = which == "both";
    for (i, (n, u)) in [("youtube", "https://www.youtube.com/"), ("twitch", "https://www.twitch.tv/")].into_iter().enumerate() {
        if !both && which != n { continue }
        let v = WebviewWindowBuilder::new(&app, format!("video-{n}"), WebviewUrl::External(u.parse().map_err(|_| "адрес")?)).title(if i == 0 { "YouTube" } else { "Twitch" })
            // без тени: из-за неё Windows оставляла невидимую рамку, и окно не доходило до края экрана
            .decorations(false).shadow(false).resizable(false).fullscreen(!both).position(p.x as f64 / k, p.y as f64 / k).additional_browser_args(BROWSER).background_color(Color(8, 8, 12, 255)).build().map_err(|e| e.to_string())?;
        let (l, half) = (p.x, (s.width / 2) as i32);
        let r = windows::Win32::Foundation::RECT { left: if both && i == 1 { l + half } else { l }, top: p.y, right: if both && i == 0 { l + half } else { l + s.width as i32 }, bottom: p.y + s.height as i32 };
        if let Ok(h) = v.hwnd() { sys::cover(h.0 as isize, r); last = h.0 as isize }
    }
    if let Some(w) = app.get_webview_window("main") { let _ = w.minimize(); }
    if last != 0 { sys::focus(last) }
    Ok(())
}

/// Время в игре: по каждой игре и по дням
fn count_time(id: &str, sec: u64) {
    let (st, day) = (config::get("stats"), sys::today());
    let old = |k: &str| st[id][k].as_u64().unwrap_or(0);
    let d = config::get("days")[&day].as_u64().unwrap_or(0);
    // для итогов года: по каждой игре и по часам суток, отдельно за каждый год
    let (y, h) = (day[..4].to_string(), sys::hour().to_string());
    let (ys, hs) = (config::get("years"), config::get("hours"));
    let was = |k: &str| ys[&y][id][k].as_u64().unwrap_or(0);
    if let Value::Object(p) = json!({ "stats": { id: { "sec": old("sec") + sec, "n": old("n") + 1 } }, "days": { &day: d + sec }, "years": { &y: { id: { "sec": was("sec") + sec, "n": was("n") + 1 } } }, "hours": { &y: { &h: hs[&y][&h].as_u64().unwrap_or(0) + sec } } }) { config::patch(&p) }
}

/// Следит за процессами игр: считает время, замечает запуск мимо JoyDock и возвращает меню, когда игра закрылась
fn watch_game(app: AppHandle) {
    let mut tick = 0u32;
    loop {
        std::thread::sleep(Duration::from_secs(3));
        tick += 1;
        let look = tick % 4 == 0;
        if !look && pad::runs().is_empty() { boost::sync(None); continue }
        let procs: Vec<PathBuf> = sys::processes().into_iter().filter_map(sys::pid_path).collect();
        let front = sys::pid_path(sys::hwnd_pid(sys::fg()));
        let known = GAMES.lock().map(|g| g.clone()).unwrap_or_default();
        let (mut changed, mut ended) = (false, vec![]);
        if let Ok(mut r) = pad::RUNS.lock() {
            if look {
                for g in known.iter().filter(|g| g["installed"] != false) {
                    let (id, dir) = (g["id"].as_str().unwrap_or(""), PathBuf::from(g["dir"].as_str().unwrap_or("")));
                    if !r.iter().any(|x| x.id == id) && procs.iter().any(|p| sys::inside(p, &dir)) { r.push(run_of(g)) }
                }
            }
            r.retain_mut(|x| {
                if procs.iter().any(|p| sys::inside(p, &x.dir)) {
                    if !x.seen { x.seen = true; x.at = Instant::now(); changed = true }
                    x.front = front.as_ref().is_some_and(|p| sys::inside(p, &x.dir));
                    if x.front { x.secs += 3 } // свёрнутая игра время не накручивает
                    return true;
                }
                let gone = x.at.elapsed() > Duration::from_secs(if x.seen { 10 } else { 600 });
                if gone { changed = true; if x.seen { ended.push(x.clone()) } }
                !gone
            });
        }
        for r in pad::runs() { if r.seen { play::learn(&r.id, &r.dir); if r.front && r.secs >= 9 { play::hint(&r.id) } } }
        boost::sync(pad::runs().iter().find(|r| r.seen && r.front));
        for x in &ended { count_time(&x.id, x.secs) }
        if changed { let _ = app.emit("running", running()); }
        if ended.iter().any(|x| x.front) && config::on("returnAfterGame") { show_main(&app) }
    }
}
fn run_of(g: &Value) -> pad::Run {
    let s = |k: &str| g[k].as_str().unwrap_or("").to_string();
    pad::Run { id: s("id"), name: s("name"), dir: s("dir").into(), seen: false, front: false, at: Instant::now(), secs: 0 }
}

/// JoyDock.exe --selftest файл.json: что программа видит в системе. Удобно приложить к сообщению об ошибке.
fn selftest(out: &str) {
    let we = games::wallpapers();
    let r = json!({ "version": env!("CARGO_PKG_VERSION"), "games": games::list(), "browsers": games::browsers(), "downloads": downloads::list(), "media": live::media(String::new()), "apps": sys::apps(), "windows": sys::windows_list(), "mixer": audio::state(), "bluetooth": sys::bluetooth(),
        "wallpaperEngine": we["exe"], "wallpapers": we["items"].as_array().map(|a| a.len()), "idleMs": sys::idle_ms(), "processes": sys::processes().len(), "icon": sys::icon(&std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(), 64).map(|s| s.len()), "settings": config::all() });
    let _ = std::fs::write(out, serde_json::to_string_pretty(&r).unwrap_or_default());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "--selftest") { return selftest(args.get(2).map(String::as_str).unwrap_or("joydock-selftest.json")) }
    if args.get(1).is_some_and(|a| a == "--friends") { return friends::child(args.get(2).map(String::as_str).unwrap_or("joydock-friends.json")) }
    if args.get(1).is_some_and(|a| a == "--guard") { return sys::guard(args.get(2).and_then(|p| p.parse().ok()).unwrap_or(0)) }
    if args.get(1).is_some_and(|a| a == "--capturetest") { let _ = std::fs::write(args.get(2).map(String::as_str).unwrap_or("joydock-capture.json"), serde_json::to_string_pretty(&capture::test()).unwrap_or_default()); return }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_main(app)))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![friends, friend_open, year_ach, steam_time, pad_arcade, ext_learn, play_info, discord_state, discord_login, discord_paste, discord_portal, settings, lang, ai_state, ai_ask, ai_key, ai_check, ai_models, ai_model, ai_site, gifts, open_gift, set_settings, games, launch_game, apps, icon, open_app, windows, focus_window, close_window, to_desktop, quit, power, windows_settings, mixer, set_volume, set_output,
            devices, rumble, gyro_calibrate, pad_test, add_mapping, idle, type_text, press, close_keyboard, wallpapers, wallpaper_engine, desktop_wallpaper, open_video, screenshot, record, rec_state, gallery, gallery_delete, gallery_show, overlay_info, overlay_close, overlay_home, overlay_exit, overlay_full, remake, we_play, open_discord, web_open, web_do, steam_ach, music_app, set_freeze, dir_ok, dirs, music_list, music_play, music_stop, weather, city_search, running, resume_game, close_game, browsers, downloads, media, media_key, party_info, open_store, web_search, update_state, update_check, update_install])
        .setup(|app| {
            let h = app.handle().clone();
            for k in ["wallFile", "introFile", "restFile", "menuFile"] { allow(&h, config::get(k).as_str().unwrap_or("")) }
            let menu = Menu::with_items(app, &[&MenuItem::with_id(app, "open", i18n::tr("Открыть JoyDock"), true, None::<&str>)?, &MenuItem::with_id(app, "quit", i18n::tr("Выход"), true, None::<&str>)?])?;
            let mut tray = TrayIconBuilder::new().tooltip("JoyDock").menu(&menu).show_menu_on_left_click(false)
                .on_menu_event(|a, e| match e.id.as_ref() { "open" => show_main(a), "quit" => { let a = a.clone(); std::thread::spawn(move || { engine::stop(); boost::off(); sys::thaw(); capture::stop(true); a.exit(0) }); }, _ => {} })
                .on_tray_icon_event(|t, e| if let TrayIconEvent::DoubleClick { .. } = e { show_main(t.app_handle()) });
            if let Some(i) = app.default_window_icon() { tray = tray.icon(i.clone()) }
            tray.build(app)?;
            let (a, b) = (h.clone(), h.clone());
            std::thread::spawn(move || pad::run(a));
            let k = h.clone();
            std::thread::spawn(move || hud::run(Some(k)));
            std::thread::spawn(move || { boost::recover(); watch_game(b) });
            std::thread::spawn(discord::run);
            std::thread::spawn(snap::run);
            let c = h.clone();
            std::thread::spawn(move || update::watch(c));
            // библиотека и программы читаются, пока открывается окно
            std::thread::spawn(|| { let v = games::list(); if let Ok(mut g) = GAMES.lock() { if g.is_empty() { *g = v } } cached_apps(); });
            show_main(&h);
            Ok(())
        })
        .on_window_event(|w, e| {
            if let WindowEvent::Destroyed = e { match w.label() { "main" => { if PAGE.lock().is_ok_and(|p| p.is_none()) { pad::MAIN.store(0, Relaxed) } pad::TEST.store(false, Relaxed); pad::ARCADE.store(false, Relaxed); pad::LEARN.store(-1, Relaxed); std::thread::spawn(engine::stop); } "keyboard" => pad::KEYBOARD.store(false, Relaxed), "overlay" => pad::OVERLAY.store(0, Relaxed), "web" => pad::WEB.store(false, Relaxed), _ => {} } }
            if let (WindowEvent::Focused(f), "main") = (e, w.label()) {
                let _ = w.app_handle().emit_to("main", "focus", *f);
                if engine::wanted() { let f = *f; std::thread::spawn(move || if f { engine::under() } else { std::thread::sleep(Duration::from_millis(350)); if sys::iconic(pad::MAIN.load(Relaxed)) { engine::hide() } }); }
            }
        })
        .build(tauri::generate_context!()).expect("JoyDock")
        // без окон программа продолжает работать: геймпад управляет рабочим столом
        .run(|_, e| if let RunEvent::ExitRequested { api, code: None, .. } = e { api.prevent_exit() });
}
