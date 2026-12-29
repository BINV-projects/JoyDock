//! Живые обои Wallpaper Engine. Сцены умеет рисовать только он сам, поэтому просим открыть их в окне и держим это окно прямо под прозрачным окном JoyDock.
use crate::{config, games, pad, sys};
use std::{path::PathBuf, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex}, time::Duration};
use tauri::{AppHandle, Emitter};

const NAME: &str = "JoyDock Wallpaper";
static BUSY: AtomicBool = AtomicBool::new(false);
static EXE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Нужны ли сейчас живые обои: видео JoyDock играет сам, без Wallpaper Engine
pub fn wanted() -> bool { config::get("wall") == "we" && matches!(config::get("weKind").as_str(), Some("scene" | "web")) }
fn is_engine(h: isize) -> bool { sys::pid_path(sys::hwnd_pid(h)).and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase())).is_some_and(|n| n.starts_with("wallpaper")) }
fn find() -> Option<isize> { sys::all_windows().into_iter().find(|h| sys::title(*h) == NAME && is_engine(*h)) }
fn running() -> bool { sys::processes().into_iter().filter_map(sys::pid_path).any(|p| p.file_name().is_some_and(|n| matches!(n.to_string_lossy().to_lowercase().as_str(), "wallpaper32.exe" | "wallpaper64.exe"))) }
fn exe() -> Option<PathBuf> { let mut e = EXE.lock().ok()?; if e.is_none() { *e = games::wallpapers()["exe"].as_str().map(PathBuf::from) } e.clone() }

/// Открывает обои в окне и подкладывает под JoyDock
pub fn play(app: &AppHandle) {
    if !wanted() || BUSY.swap(true, Relaxed) { return }
    let app = app.clone();
    std::thread::spawn(move || {
        let ok = (|| {
            let (exe, project) = (exe()?, config::get("wallProject").as_str()?.to_string());
            if !std::path::Path::new(&project).is_file() { return None }
            let run = |a: &[&str]| std::process::Command::new(&exe).args(a).spawn().ok();
            if !running() { run(&[])?; for _ in 0..24 { std::thread::sleep(Duration::from_millis(250)); if running() { break } } std::thread::sleep(Duration::from_secs(3)); }
            let r = sys::monitor_rect(sys::monitor_of(pad::MAIN.load(Relaxed)));
            let n = [r.right - r.left, r.bottom - r.top, r.left, r.top].map(|v| v.to_string());
            run(&["-control", "openWallpaper", "-file", &project, "-playInWindow", NAME, "-width", &n[0], "-height", &n[1], "-x", &n[2], "-y", &n[3], "-borderless"])?;
            for _ in 0..48 { std::thread::sleep(Duration::from_millis(250)); if find().is_some() { break } }
            std::thread::sleep(Duration::from_millis(400));
            find()
        })();
        BUSY.store(false, Relaxed);
        // пока обои открывались, JoyDock могли закрыть или выбрать другое
        if pad::MAIN.load(Relaxed) == 0 || !wanted() { return stop() }
        if ok.is_some() { under() }
        let _ = app.emit_to("main", "we", ok.is_some());
    });
}
/// Ставит окно обоев точно под JoyDock
pub fn under() { let m = pad::MAIN.load(Relaxed); if m == 0 { return } if let Some(h) = find() { sys::slide_under(h, m, sys::monitor_rect(sys::monitor_of(m))) } }
pub fn hide() { if let Some(h) = find() { sys::hide_window(h) } }
pub fn stop() { if find().is_none() { return } if let Some(e) = exe() { let _ = std::process::Command::new(e).args(["-control", "closeWallpaper", "-location", NAME]).spawn(); } }
