//! Ускорение игры: всё, что можно отдать игре, не трогая её графику. После игры или при сворачивании всё возвращается.
use crate::{audio, config, pad::Run, sys};
use std::{path::{Path, PathBuf}, sync::Mutex};
use windows::{core::GUID, Win32::{Foundation::{CloseHandle, LocalFree, HLOCAL}, System::{Power::*, Threading::*}}};
use winreg::{enums::*, RegKey};

const HIGH: GUID = GUID::from_u128(0x8c5e7fda_e8bf_4a96_9a85_a6e23a8c635c);
const ULTIMATE: GUID = GUID::from_u128(0xe9a42b02_d5df_448d_aa00_03f14749eb61);
/// Их замедлять нельзя: лаунчеры, звонки, запись, рабочий стол
const KEEP: [&str; 30] = ["explorer.exe", "steam.exe", "steamwebhelper.exe", "epicgameslauncher.exe", "galaxyclient.exe", "eadesktop.exe", "ealauncher.exe", "battle.net.exe", "riotclientservices.exe", "riotclientux.exe", "ubisoftconnect.exe", "upc.exe", "launcher.exe", "discord.exe", "discordptb.exe", "discordcanary.exe", "obs64.exe", "obs32.exe", "ts3client_win64.exe", "teamspeak.exe", "zoom.exe", "teams.exe", "ms-teams.exe", "telegram.exe", "whatsapp.exe", "skype.exe", "voicemeeter.exe", "voicemeeterpro.exe", "ds4windows.exe", "msiafterburner.exe"];

#[derive(Default)]
struct On { dir: PathBuf, power: Option<GUID>, touched: Vec<(u32, u32, u32)> }
static ON: Mutex<Option<On>> = Mutex::new(None);

fn class(pid: u32) -> u32 { unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).map(|h| { let c = GetPriorityClass(h); let _ = CloseHandle(h); c }).unwrap_or(0) } }
/// Меняем только обычный приоритет: если программа или человек выбрали свой, он остаётся
fn shift(pid: u32, from: u32, to: u32) -> bool {
    if class(pid) != from { return false }
    unsafe { OpenProcess(PROCESS_SET_INFORMATION, false, pid).map(|h| { let ok = SetPriorityClass(h, PROCESS_CREATION_FLAGS(to)).is_ok(); let _ = CloseHandle(h); ok }).unwrap_or(false) }
}
fn plan() -> Option<GUID> { unsafe { let mut p = std::ptr::null_mut(); if PowerGetActiveScheme(None, &mut p).is_err() || p.is_null() { return None } let g = *p; let _ = LocalFree(Some(HLOCAL(p as *mut _))); Some(g) } }
fn set_plan(g: &GUID) -> bool { unsafe { PowerSetActiveScheme(None, Some(g)).is_ok() } }
fn plugged() -> bool { unsafe { let mut s = SYSTEM_POWER_STATUS::default(); GetSystemPowerStatus(&mut s).is_err() || s.ACLineStatus != 0 } }
fn remember(g: Option<GUID>) { if let serde_json::Value::Object(p) = serde_json::json!({ "powerWas": g.map(|g| format!("{:032x}", g.to_u128())).unwrap_or_default() }) { config::patch(&p) } }

/// Прошлый раз JoyDock закрыли посреди игры: возвращаем схему питания
pub fn recover() {
    let was = config::get("powerWas"); let Some(s) = was.as_str().filter(|s| !s.is_empty()) else { return };
    if let Ok(v) = u128::from_str_radix(s, 16) { if plan() == Some(HIGH) { set_plan(&GUID::from_u128(v)); } }
    remember(None);
}

/// На ноутбуках с двумя видеокартами игра должна брать мощную. Свой выбор человека не трогаем; действует со следующего запуска
fn strong_gpu(exe: &Path) {
    let Ok((k, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(r"Software\Microsoft\DirectX\UserGpuPreferences") else { return };
    let n = exe.to_string_lossy().into_owned();
    if k.get_value::<String, _>(&n).is_err() { let _ = k.set_value(&n, &"GpuPreference=2;"); }
}

/// Вызывается раз в 3 секунды. game — игра, которая сейчас на экране
pub fn sync(game: Option<&Run>) {
    let Ok(mut on) = ON.lock() else { return };
    let game = game.filter(|_| config::on("boost"));
    if on.as_ref().is_some_and(|o| game.is_none_or(|g| g.dir != o.dir)) { if let Some(o) = on.take() { undo(o) } }
    let Some(g) = game else { return };
    let fresh = on.is_none();
    let o = on.get_or_insert_with(|| On { dir: g.dir.clone(), ..Default::default() });
    let mine = std::process::id();
    let procs: Vec<(u32, PathBuf)> = sys::processes().into_iter().filter(|p| *p != mine).filter_map(|p| Some((p, sys::pid_path(p)?))).collect();
    for (pid, _) in procs.iter().filter(|p| sys::inside(&p.1, &g.dir)) {
        if !o.touched.iter().any(|t| t.0 == *pid) && shift(*pid, NORMAL_PRIORITY_CLASS.0, ABOVE_NORMAL_PRIORITY_CLASS.0) { o.touched.push((*pid, NORMAL_PRIORITY_CLASS.0, ABOVE_NORMAL_PRIORITY_CLASS.0)) }
    }
    if !fresh { return }
    if let Some(p) = sys::pid_path(sys::hwnd_pid(sys::fg())).filter(|p| sys::inside(p, &g.dir)) { strong_gpu(&p) }
    if plugged() { if let Some(was) = plan().filter(|p| *p != HIGH && *p != ULTIMATE) { if set_plan(&HIGH) { o.power = Some(was); remember(Some(was)) } } }
    // программы с окнами, которые молчат, уступают процессор игре
    let loud: Vec<String> = audio::state()["apps"].as_array().into_iter().flatten().filter_map(|a| a["path"].as_str().map(|s| s.to_lowercase())).collect();
    let mut quiet: Vec<PathBuf> = sys::windows_list().iter().filter_map(|w| sys::pid_path(sys::hwnd_pid(w["id"].as_str()?.parse().ok()?))).collect(); quiet.sort(); quiet.dedup();
    let me = std::env::current_exe().unwrap_or_default();
    quiet.retain(|p| !sys::inside(p, &g.dir) && *p != me && !sys::inside(p, Path::new(&std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into()))) && !loud.contains(&p.to_string_lossy().to_lowercase()) && !KEEP.contains(&p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default().as_str()));
    for (pid, _) in procs.iter().filter(|p| quiet.contains(&p.1)) { if shift(*pid, NORMAL_PRIORITY_CLASS.0, BELOW_NORMAL_PRIORITY_CLASS.0) { o.touched.push((*pid, NORMAL_PRIORITY_CLASS.0, BELOW_NORMAL_PRIORITY_CLASS.0)) } }
}
fn undo(o: On) {
    for (pid, was, now) in o.touched { shift(pid, now, was); }
    if let Some(p) = o.power { if plan() == Some(HIGH) { set_plan(&p); } remember(None) }
}
pub fn off() { if let Ok(mut o) = ON.lock() { if let Some(o) = o.take() { undo(o) } } }

#[cfg(test)]
mod tests {
    use super::*;
    /// «Игра» получает приоритет, а после сворачивания всё как было
    #[test] fn up_and_back() {
        let np = Path::new(r"C:\windows\system32\notepad.exe"); if !np.exists() { return }
        let dir = std::env::temp_dir().join("jdgame"); let _ = std::fs::create_dir_all(&dir); let exe = dir.join("game.exe"); std::fs::copy(np, &exe).unwrap();
        let mut c = std::process::Command::new(&exe).spawn().unwrap(); std::thread::sleep(std::time::Duration::from_millis(1500));
        let r = Run { id: "t".into(), name: "t".into(), dir: dir.clone(), seen: true, front: true, at: std::time::Instant::now(), secs: 0 };
        assert_eq!(class(c.id()), NORMAL_PRIORITY_CLASS.0); sync(Some(&r)); let up = class(c.id()); sync(None); let back = class(c.id());
        println!("схема питания: {:?}", plan()); let _ = c.kill(); let _ = c.wait();
        assert_eq!((up, back), (ABOVE_NORMAL_PRIORITY_CLASS.0, NORMAL_PRIORITY_CLASS.0));
    }
}
