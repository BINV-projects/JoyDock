//! Друзья Steam. Список и статусы отдаёт сам запущенный Steam через steamclient64.dll.
//! Чужая библиотека грузится в отдельном процессе (JoyDock.exe --friends файл), чтобы её сбой не закрыл JoyDock.
//! Если Steam закрыт, имена берутся из localconfig.vdf, статусов тогда нет.
use crate::{games::steam_root, library, sys};
use serde_json::{json, Value};
use std::{collections::HashSet, ffi::{c_char, c_int, c_void, CStr}, fs, path::Path, time::{Duration, Instant}};
use windows::{core::{s, PCWSTR}, Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_WITH_ALTERED_SEARCH_PATH}};
use winreg::{enums::*, RegKey};

const BASE: u64 = 0x0110_0001_0000_0000;
type This = *mut *const *const c_void;
#[repr(C)] #[derive(Default)] struct Playing { game: u64, ip: u32, port: u16, query: u16, lobby: u64 }

/// Метод интерфейса по его месту в таблице
unsafe fn at<T: Copy>(o: This, i: usize) -> T { unsafe { std::mem::transmute_copy::<*const c_void, T>(&*(*o).add(i)) } }

fn me() -> u32 { RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam\ActiveProcess").and_then(|k| k.get_value("ActiveUser")).unwrap_or(0) }

/// Работает в отдельном процессе
pub fn child(out: &str) {
    let r = steam_root().and_then(|r| unsafe { live(&r) });
    let _ = fs::write(out, serde_json::to_vec(&r).unwrap_or_default());
}
unsafe fn live(root: &Path) -> Option<Vec<Value>> {
    unsafe {
        // с номером игры Steam показал бы друзьям, что она запущена
        for k in ["SteamAppId", "SteamGameId", "SteamOverlayGameId"] { std::env::remove_var(k) }
        let dll: Vec<u16> = root.join("steamclient64.dll").to_string_lossy().encode_utf16().chain([0]).collect();
        let m = LoadLibraryExW(PCWSTR(dll.as_ptr()), None, LOAD_WITH_ALTERED_SEARCH_PATH).ok()?;
        let create: unsafe extern "C" fn(*const c_char, *mut c_int) -> This = std::mem::transmute(GetProcAddress(m, s!("CreateInterface"))?);
        let c = create(c"SteamClient018".as_ptr(), std::ptr::null_mut());
        if c.is_null() { return None }
        let pipe = at::<unsafe extern "system" fn(This) -> i32>(c, 0)(c);
        if pipe == 0 { return None }
        let user = at::<unsafe extern "system" fn(This, i32) -> i32>(c, 2)(c, pipe);
        let r = if user == 0 { None } else { people(at::<unsafe extern "system" fn(This, i32, i32, *const c_char) -> This>(c, 8)(c, user, pipe, c"SteamFriends017".as_ptr())) };
        if user != 0 { at::<unsafe extern "system" fn(This, i32, i32)>(c, 4)(c, pipe, user) }
        at::<unsafe extern "system" fn(This, i32) -> bool>(c, 1)(c, pipe);
        r
    }
}
unsafe fn people(f: This) -> Option<Vec<Value>> {
    if f.is_null() { return None }
    const REAL: c_int = 4; // взаимные друзья, без заявок и заблокированных
    unsafe {
        let count = at::<unsafe extern "system" fn(This, c_int) -> c_int>(f, 3);
        let id_of = at::<unsafe extern "system" fn(This, *mut u64, c_int, c_int) -> *mut u64>(f, 4);
        let state = at::<unsafe extern "system" fn(This, u64) -> c_int>(f, 6);
        let name = at::<unsafe extern "system" fn(This, u64) -> *const c_char>(f, 7);
        let game = at::<unsafe extern "system" fn(This, u64, *mut Playing) -> bool>(f, 8);
        // после подключения статусы приходят не сразу
        let t = Instant::now();
        while count(f, REAL) <= 0 && t.elapsed() < Duration::from_secs(2) { std::thread::sleep(Duration::from_millis(100)) }
        std::thread::sleep(Duration::from_millis(250));
        let n = count(f, REAL);
        if n < 0 { return None }
        Some((0..n.min(2000)).filter_map(|i| {
            let mut id = 0u64; id_of(f, &mut id, i, REAL);
            if id >> 32 != BASE >> 32 { return None }
            let (p, mut g) = (name(f, id), Playing::default());
            let on = game(f, id, &mut g);
            Some(json!({ "id": id.to_string(), "name": if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() }, "state": state(f, id), "app": if on { (g.game & 0xff_ffff) as u32 } else { 0 }, "own": on && g.game >> 24 & 0xff != 0 }))
        }).collect())
    }
}

/// Имена друзей из localconfig.vdf: раздел friends, где ключ это номер аккаунта
fn known(text: &str, me: u32) -> Vec<(u32, String)> {
    let (mut path, mut key, mut out, mut tags): (Vec<String>, Option<String>, Vec<(u32, String)>, HashSet<u32>) = (vec![], None, vec![], HashSet::new());
    let mut it = text.chars();
    while let Some(c) = it.next() {
        match c {
            '"' => {
                let mut t = String::new();
                while let Some(c) = it.next() { match c { '"' => break, '\\' => t.extend(it.next()), c => t.push(c) } }
                match key.take() {
                    None => key = Some(t),
                    Some(k) => if path.len() == 3 && path[1].eq_ignore_ascii_case("friends") { if let Ok(id) = path[2].parse::<u32>() {
                        if k.eq_ignore_ascii_case("name") && id != me && id != 0 { out.push((id, t)) } else if k.eq_ignore_ascii_case("tag") { tags.insert(id); }
                    } }
                }
            }
            '{' => path.push(key.take().unwrap_or_default()),
            '}' => { path.pop(); key = None }
            _ => {}
        }
    }
    out.retain(|x| !tags.contains(&x.0)); // у групп есть метка
    out
}

/// Программы, которые умеют показывать своих друзей сами
const APPS: [(&str, &str, &str, &str); 6] = [("epic", "Epic Games", "com.epicgames.launcher", "com.epicgames.launcher://"), ("gog", "GOG Galaxy", "goggalaxy", "goggalaxy://"), ("discord", "Discord", "discord", "discord://-/channels/@me"), ("ea", "EA app", "origin2", "origin2://"), ("ubi", "Ubisoft Connect", "uplay", "uplay://"), ("bnet", "Battle.net", "battlenet", "battlenet://")];
pub fn open(which: &str, id: &str) -> bool {
    if which == "steam" { return sys::shell_open("steam://open/friends", "", "") }
    if which == "chat" || which == "page" {
        if id.len() != 17 || !id.chars().all(|c| c.is_ascii_digit()) { return false }
        return sys::shell_open(&if which == "chat" { format!("steam://friends/message/{id}") } else { format!("steam://url/SteamIDPage/{id}") }, "", "");
    }
    APPS.iter().find(|a| a.0 == which).is_some_and(|a| sys::shell_open(a.3, "", ""))
}

pub fn list() -> Value {
    let apps: Vec<Value> = APPS.iter().filter(|a| RegKey::predef(HKEY_CLASSES_ROOT).open_subkey(a.2).is_ok()).map(|a| json!({ "id": a.0, "name": a.1 })).collect();
    let Some(root) = steam_root() else { return json!({ "steam": false, "live": false, "list": [], "apps": apps }) };
    let me = me();
    let mut l: Vec<_> = fs::read_dir(root.join("userdata")).into_iter().flatten().flatten().filter(|u| me == 0 || u.file_name().to_string_lossy() == me.to_string()).map(|u| (u.file_name().to_string_lossy().parse().unwrap_or(0u32), u.path().join("config").join("localconfig.vdf"))).filter(|p| p.1.is_file()).collect();
    l.sort_by_key(|p| p.1.metadata().and_then(|m| m.modified()).ok());
    let names: Vec<(u32, String)> = l.last().and_then(|p| Some(known(&sys::read(&p.1)?, p.0))).unwrap_or_default();
    let now = if me != 0 { ask() } else { None };
    let on = now.is_some();
    let mut v = now.unwrap_or_else(|| names.iter().map(|(i, n)| json!({ "id": (BASE + *i as u64).to_string(), "name": n, "state": null, "app": 0 })).collect());
    let games = library::titles(&root, &v.iter().filter(|f| f["own"] != true).filter_map(|f| f["app"].as_u64()).filter(|a| *a > 0).map(|a| a as u32).collect());
    for f in &mut v {
        let id = f["id"].as_str().unwrap_or("").to_string();
        if matches!(f["name"].as_str(), None | Some("" | "[unknown]")) { let n = names.iter().find(|x| (BASE + x.0 as u64).to_string() == id).map(|x| x.1.clone()); f["name"] = n.unwrap_or_else(|| "Steam".into()).into() }
        if let Some(n) = f["app"].as_u64().and_then(|a| games.get(&(a as u32))) { f["game"] = n.clone().into() }
        if let Some(p) = [root.join("config").join("avatarcache"), root.join("appcache").join("avatarcache")].iter().map(|d| d.join(format!("{id}.png"))).find(|p| p.is_file()) { f["pic"] = p.to_string_lossy().into_owned().into() }
    }
    json!({ "steam": true, "live": on, "list": v, "apps": apps })
}
fn ask() -> Option<Vec<Value>> {
    use std::os::windows::process::CommandExt;
    let out = std::env::temp_dir().join(format!("joydock-friends-{}.json", std::process::id()));
    let _ = fs::remove_file(&out);
    let mut p = std::process::Command::new(std::env::current_exe().ok()?).arg("--friends").arg(&out).creation_flags(0x0800_0000).spawn().ok()?;
    let t = Instant::now();
    while p.try_wait().ok()?.is_none() { if t.elapsed() > Duration::from_secs(8) { let _ = p.kill(); let _ = p.wait(); break } std::thread::sleep(Duration::from_millis(40)) }
    let r = fs::read(&out).ok().and_then(|b| serde_json::from_slice::<Option<Vec<Value>>>(&b).ok()).flatten();
    let _ = fs::remove_file(&out);
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn friend_names() {
        let t = r#""UserLocalConfigStore" { "friends" { "PersonaName" "Я" "77" { "name" "Я" } "101" { "NameHistory" { "0" "Старое" } "name" "Лёша \"Кот\"" "avatar" "ab" } "202" { "name" "Группа" "tag" "GRP" } } "Software" { "x" { "303" { "name" "нет" } } } }"#;
        assert_eq!(known(t, 77), vec![(101, "Лёша \"Кот\"".to_string())]);
        assert_eq!((BASE + 101).to_string().len(), 17);
    }
    #[test] fn only_safe_links() { assert!(!open("chat", "1; calc") && !open("page", "../../x") && !open("нет", "")); }
    #[test] fn game_info_layout() { assert_eq!(std::mem::size_of::<Playing>(), 24); }
    /// Поддельный Steam с такими же таблицами методов: проверяет порядок и способ вызова
    #[test] fn reads_people() {
        unsafe extern "system" fn count(_: This, f: c_int) -> c_int { if f == 4 { 2 } else { 0 } }
        unsafe extern "system" fn by(_: This, o: *mut u64, i: c_int, _: c_int) -> *mut u64 { unsafe { *o = if i == 0 { BASE + 5 } else { 7 } }; o }
        unsafe extern "system" fn st(_: This, id: u64) -> c_int { if id == BASE + 5 { 1 } else { 0 } }
        unsafe extern "system" fn nm(_: This, _: u64) -> *const c_char { c"Bob".as_ptr() }
        unsafe extern "system" fn gm(_: This, _: u64, g: *mut Playing) -> bool { unsafe { (*g).game = 105600 }; true }
        let z = std::ptr::null::<c_void>();
        let t: [*const c_void; 9] = [z, z, z, count as _, by as _, z, st as _, nm as _, gm as _];
        let mut o = t.as_ptr();
        let v = unsafe { people(&mut o) }.unwrap();
        assert_eq!(v.len(), 1); assert_eq!(v[0]["name"], "Bob"); assert_eq!(v[0]["app"], 105600); assert_eq!(v[0]["state"], 1);
    }
}
