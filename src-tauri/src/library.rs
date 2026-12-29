//! Купленные, но не установленные игры: читаем то, что лаунчеры сами хранят на этом компьютере. Вход и интернет не нужны.
use crate::{games::steam_root, sys};
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet}, ffi::{c_char, c_int, c_void, CStr, CString}, fs, path::{Path, PathBuf}, sync::Mutex, time::{Duration, Instant}};
use winreg::{enums::*, RegKey};

// ---------- Steam: база названий ----------
fn u32_at(b: &[u8], i: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?)) }
fn cstr(b: &[u8], i: &mut usize) -> Option<String> { let n = b.get(*i..)?.iter().position(|c| *c == 0)?; let s = String::from_utf8_lossy(&b[*i..*i + n]).into_owned(); *i += n + 1; Some(s) }

/// Название и тип программы из двоичного описания. С версии 41 ключи записаны номерами в таблице строк.
fn describe(b: &[u8], keys: Option<&[&str]>) -> Option<(String, String)> {
    fn dir(b: &[u8], i: &mut usize, keys: Option<&[&str]>, deep: u8, common: bool, out: &mut (String, String)) -> Option<()> {
        if deep > 40 { return None }
        loop {
            let Some(&t) = b.get(*i) else { return if deep == 0 { Some(()) } else { None } };
            *i += 1;
            if t == 8 { return Some(()) }
            let k: String = match keys { Some(l) => { let n = u32_at(b, *i)? as usize; *i += 4; l.get(n)?.to_string() } None => cstr(b, i)? };
            match t {
                0 => dir(b, i, keys, deep + 1, deep <= 1 && k.eq_ignore_ascii_case("common"), out)?,
                1 => { let v = cstr(b, i)?; if common { if k.eq_ignore_ascii_case("name") { out.0 = v } else if k.eq_ignore_ascii_case("type") { out.1 = v } } }
                2 | 3 | 4 | 6 => *i += 4,
                7 | 10 => *i += 8,
                _ => return None,
            }
            // всё нужное лежит в начале, остальное можно не читать
            if !out.0.is_empty() && !out.1.is_empty() { return Some(()) }
        }
    }
    let mut out = (String::new(), String::new());
    let _ = dir(b, &mut 0, keys, 0, false, &mut out);
    (!out.0.is_empty()).then_some(out)
}
fn is_game(kind: &str) -> bool { kind.eq_ignore_ascii_case("game") }

/// Старый общий файл appinfo.vdf, версии 39–41
fn single(b: &[u8], want: &HashSet<u32>, out: &mut HashMap<u32, Option<String>>) -> Option<()> { single_with(b, want, &mut |id, x, k| { out.insert(id, describe(x, k).filter(|d| is_game(&d.1)).map(|d| d.0)); }) }
fn single_with(b: &[u8], want: &HashSet<u32>, take: &mut dyn FnMut(u32, &[u8], Option<&[&str]>)) -> Option<()> {
    let ver = u32_at(b, 0)?;
    if ver >> 8 != 0x075644 { return None }
    let v = ver & 0xff;
    let (table, mut i, skip) = match v { 0x29 => (Some(i64::from_le_bytes(b.get(8..16)?.try_into().ok()?) as usize), 16, 60), 0x28 => (None, 8, 60), 0x27 => (None, 8, 40), _ => return None };
    let keys: Option<Vec<&str>> = match table { Some(o) => { let n = u32_at(b, o)? as usize; Some(b.get(o + 4..)?.split(|c| *c == 0).take(n).map(|s| std::str::from_utf8(s).unwrap_or("")).collect()) } None => None };
    while let Some(id) = u32_at(b, i) {
        if id == 0 { break }
        let size = u32_at(b, i + 4)? as usize;
        if want.contains(&id) { if let Some(x) = b.get(i + 8 + skip..i + 8 + size) { take(id, x, keys.as_deref()); } }
        i += 8 + size;
    }
    Some(())
}
/// С декабря 2026 года Steam хранит описания в 256 файлах, номер файла считается из номера игры
pub fn shard_of(id: u32) -> u8 { let mut h = id; h ^= h >> 16; h = h.wrapping_mul(0x85EB_CA6B); h ^= h >> 13; h = h.wrapping_mul(0xC2B2_AE35); h ^= h >> 16; h as u8 }
fn shard(b: &[u8], want: &HashSet<u32>, out: &mut HashMap<u32, Option<String>>) -> Option<()> { shard_with(b, want, &mut |id, x, k| { out.insert(id, x.and_then(|x| describe(x, k)).map(|d| d.0)); }) }
/// None вместо описания, если это не игра
fn shard_with(b: &[u8], want: &HashSet<u32>, take: &mut dyn FnMut(u32, Option<&[u8]>, Option<&[&str]>)) -> Option<()> {
    if u32_at(b, 0)? != 0x0756_442A { return None }
    let (n, index, table) = (u32_at(b, 16)?, u32_at(b, 20)? as usize, u32_at(b, 28)? as usize);
    let strings = b.get(44 + index..44 + index + table)?;
    let data = 44 + index + table;
    let mut keys: Option<Vec<&str>> = None;
    let mut i = 44;
    for _ in 0..n {
        let (id, off, size, more) = (u32_at(b, i)?, u32_at(b, i + 4)? as usize, u32_at(b, i + 8)? as usize, u32_at(b, i + 12)? as usize);
        if want.contains(&id) {
            if u32_at(b, i + 53)? & 1 != 0 {
                let k = keys.get_or_insert_with(|| strings.split(|c| *c == 0).map(|s| std::str::from_utf8(s).unwrap_or("")).collect());
                take(id, b.get(data + off + 20..data + off + size), Some(k));
            } else { take(id, None, None) }
        }
        i += 16 + more;
    }
    Some(())
}
/// Что сказано в магазине: поддержка геймпада (full, partial или пусто) и метки по убыванию важности
#[derive(Default, Debug)]
pub struct Traits { pub support: String, pub tags: Vec<u32> }
fn read_traits(b: &[u8], keys: Option<&[&str]>) -> Traits {
    fn dir(b: &[u8], i: &mut usize, keys: Option<&[&str]>, path: &mut Vec<String>, out: &mut Traits) -> Option<()> {
        if path.len() > 40 { return None }
        loop {
            let Some(&t) = b.get(*i) else { return None };
            *i += 1;
            if t == 8 { return Some(()) }
            let k: String = match keys { Some(l) => { let n = u32_at(b, *i)? as usize; *i += 4; l.get(n)?.to_string() } None => cstr(b, i)? }.to_lowercase();
            let near = path.last().map(String::as_str).unwrap_or("");
            match t {
                0 => { path.push(k); dir(b, i, keys, path, out)?; path.pop(); }
                1 => { let v = cstr(b, i)?; if near == "common" && k == "controller_support" && v != "none" { out.support = v } }
                2 => { let v = u32_at(b, *i)?; *i += 4; if near == "store_tags" && path.len() >= 2 && path[path.len() - 2] == "common" { out.tags.push(v) } }
                3 | 4 | 6 => *i += 4,
                7 | 10 => *i += 8,
                _ => return None,
            }
        }
    }
    let mut out = Traits::default();
    let _ = dir(b, &mut 0, keys, &mut vec![], &mut out);
    out
}
pub fn traits(root: &Path, id: u32) -> Option<Traits> {
    let (want, cache, mut out) = (HashSet::from([id]), root.join("appcache"), None);
    if let Ok(b) = fs::read(cache.join("appinfo").join(format!("appinfo_{:02x}.vdf", shard_of(id)))) { let _ = shard_with(&b, &want, &mut |_, x, k| out = x.map(|x| read_traits(x, k))); }
    if out.is_none() { if let Ok(b) = fs::read(cache.join("appinfo.vdf")) { let _ = single_with(&b, &want, &mut |_, x, k| out = Some(read_traits(x, k))); } }
    out
}

/// Название для игр, None для программ, дополнений и инструментов
fn names(root: &Path, want: &HashSet<u32>) -> HashMap<u32, Option<String>> {
    let (mut out, cache) = (HashMap::new(), root.join("appcache"));
    let parts: HashSet<u8> = want.iter().map(|i| shard_of(*i)).collect();
    for p in parts { if let Ok(b) = fs::read(cache.join("appinfo").join(format!("appinfo_{p:02x}.vdf"))) { let _ = shard(&b, want, &mut out); } }
    if want.iter().any(|i| !out.contains_key(i)) { if let Ok(b) = fs::read(cache.join("appinfo.vdf")) { let _ = single(&b, want, &mut out); } }
    out
}

/// Названия игр по номерам, для друзей
pub fn titles(root: &Path, ids: &HashSet<u32>) -> HashMap<u32, String> { if ids.is_empty() { return HashMap::new() } names(root, ids).into_iter().filter_map(|(i, n)| Some((i, n?))).collect() }
static KINDS: Mutex<Option<HashMap<u32, bool>>> = Mutex::new(None);
/// Какие из установленных в Steam не игры, а программы: OBS Studio, Wallpaper Engine и подобные
pub fn programs(root: &Path, ids: &HashSet<u32>) -> HashSet<u32> {
    let mut g = KINDS.lock().unwrap_or_else(|e| e.into_inner());
    let known = g.get_or_insert_with(|| HashMap::from([(1905180, true), (431960, true)]));
    let want: HashSet<u32> = ids.iter().filter(|i| !known.contains_key(i)).copied().collect();
    if !want.is_empty() { known.extend(names(root, &want).into_iter().map(|(i, n)| (i, n.is_none()))) }
    ids.iter().filter(|i| known.get(i) == Some(&true)).copied().collect()
}

/// Игры, в которые человек играл: номер и время последнего запуска
fn played(text: &str) -> Vec<(u32, u64)> { field(text, "LastPlayed") }
/// Число из раздела игр в localconfig.vdf
fn field(text: &str, name: &str) -> Vec<(u32, u64)> {
    let (mut path, mut key, mut out): (Vec<String>, Option<String>, Vec<(u32, u64)>) = (vec![], None, vec![]);
    let mut it = text.chars();
    while let Some(c) = it.next() {
        match c {
            '"' => {
                let mut t = String::new();
                while let Some(c) = it.next() { match c { '"' => break, '\\' => t.extend(it.next()), c => t.push(c) } }
                match key.take() {
                    None => key = Some(t),
                    Some(k) => if k.eq_ignore_ascii_case(name) && path.len() >= 2 && path[path.len() - 2].eq_ignore_ascii_case("apps") {
                        if let (Ok(id), Ok(at)) = (path[path.len() - 1].parse(), t.parse()) { out.push((id, at)) }
                    }
                }
            }
            '{' => path.push(key.take().unwrap_or_default()),
            '}' => { path.pop(); key = None }
            _ => {}
        }
    }
    out
}

/// Минуты в играх по данным самого Steam: за всё время и за две недели
pub fn steam_time() -> Value {
    let mut out = serde_json::Map::new();
    let Some(root) = steam_root() else { return out.into() };
    let me: u32 = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam\ActiveProcess").and_then(|k| k.get_value("ActiveUser")).unwrap_or(0);
    // вошли в Steam: берём этот аккаунт, иначе тот, чьи настройки свежее
    let mut l: Vec<_> = fs::read_dir(root.join("userdata")).into_iter().flatten().flatten().filter(|u| me == 0 || u.file_name().to_string_lossy() == me.to_string()).map(|u| u.path().join("config").join("localconfig.vdf")).filter(|p| p.is_file()).collect();
    l.sort_by_key(|p| p.metadata().and_then(|m| m.modified()).ok());
    if let Some(t) = l.last().and_then(|p| sys::read(p)) {
        for (k, i) in [("Playtime", 0), ("Playtime2wks", 1)] { for (id, m) in field(&t, k) { let e = out.entry(id.to_string()).or_insert(json!([0, 0])); e[i] = m.into() } }
    }
    out.into()
}

static NAMES: Mutex<Option<(Instant, HashMap<u32, Option<String>>)>> = Mutex::new(None);
pub fn steam(installed: &HashSet<u32>, cover: impl Fn(&str) -> Option<PathBuf>) -> Vec<Value> {
    let Some(root) = steam_root() else { return vec![] };
    let mut last: HashMap<u32, u64> = HashMap::new();
    // Steam кладёт сюда картинки каждой игры из библиотеки, в том числе не установленной
    for f in fs::read_dir(root.join("appcache").join("librarycache")).into_iter().flatten().flatten() {
        let n = f.file_name().to_string_lossy().into_owned();
        if let Ok(id) = n.split(['_', '.']).next().unwrap_or("").parse() { last.entry(id).or_insert(0); }
    }
    let me: u32 = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam\ActiveProcess").and_then(|k| k.get_value("ActiveUser")).unwrap_or(0);
    for u in fs::read_dir(root.join("userdata")).into_iter().flatten().flatten() {
        if me != 0 && u.file_name().to_string_lossy() != me.to_string() { continue }
        if let Some(t) = sys::read(u.path().join("config").join("localconfig.vdf")) { for (id, at) in played(&t) { let e = last.entry(id).or_insert(0); *e = (*e).max(at) } }
    }
    last.retain(|id, _| *id != 0 && !installed.contains(id) && *id != 228980 && *id != 431960);
    let Ok(mut g) = NAMES.lock() else { return vec![] };
    let (at, known) = g.get_or_insert_with(|| (Instant::now() - Duration::from_secs(3600), HashMap::new()));
    let miss: HashSet<u32> = last.keys().filter(|i| !known.contains_key(i)).copied().collect();
    if !miss.is_empty() && at.elapsed() > Duration::from_secs(20) { known.extend(names(&root, &miss)); *at = Instant::now(); }
    last.iter().filter_map(|(id, at)| {
        let name = known.get(id)?.as_ref()?;
        let s = id.to_string();
        Some(json!({ "id": format!("steam:{s}"), "name": name, "source": "steam", "installed": false, "ready": false, "dir": "", "last": at, "run": format!("steam://install/{s}"),
            "cover": cover(&s).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{s}/header.jpg")) }))
    }).collect()
}

// ---------- Epic Games: каталог лаунчера ----------
pub fn epic(base: &Path, installed: &HashSet<String>) -> Vec<Value> { fs::read(base.join(r"Epic\EpicGamesLauncher\Data\Catalog\catcache.bin")).map(|b| epic_from(&b, installed)).unwrap_or_default() }
fn epic_from(b: &[u8], installed: &HashSet<String>) -> Vec<Value> {
    use base64::Engine;
    let b: Vec<u8> = b.iter().copied().filter(|c| !c.is_ascii_whitespace() && *c != 0).collect();
    let Some(Value::Array(l)) = base64::engine::general_purpose::STANDARD.decode(b).ok().and_then(|t| serde_json::from_slice(&t).ok()) else { return vec![] };
    l.iter().filter_map(|g| {
        let cat = |n: &str| g["categories"].as_array().is_some_and(|a| a.iter().any(|c| c["path"] == n));
        if !cat("games") || cat("addons") || cat("digitalextras") || g["mainGameItem"].as_object().is_some_and(|m| !m.is_empty()) { return None }
        let app = g["releaseInfo"].as_array()?.iter().find_map(|r| r["appId"].as_str()).filter(|a| !a.is_empty())?;
        let (ns, id, name) = (g["namespace"].as_str()?, g["id"].as_str()?, g["title"].as_str()?);
        if installed.contains(app) { return None }
        let art = |t: &str| g["keyImages"].as_array()?.iter().find(|i| i["type"] == t)?["url"].as_str().filter(|u| u.starts_with("https://")).map(String::from);
        Some(json!({ "id": format!("epic:{app}"), "name": name, "source": "epic", "installed": false, "ready": false, "dir": "", "last": 0, "cover": art("DieselGameBox").or_else(|| art("DieselGameBoxTall")),
            "run": format!("com.epicgames.launcher://apps/{ns}%3A{id}%3A{app}?action=install") }))
    }).collect()
}

// ---------- GOG Galaxy: база SQLite, читаем библиотекой из самой Windows ----------
type Db = *mut c_void;
struct Sql { open: unsafe extern "C" fn(*const c_char, *mut Db, c_int, *const c_char) -> c_int, close: unsafe extern "C" fn(Db) -> c_int, wait: unsafe extern "C" fn(Db, c_int) -> c_int,
    prepare: unsafe extern "C" fn(Db, *const c_char, c_int, *mut Db, *mut *const c_char) -> c_int, step: unsafe extern "C" fn(Db) -> c_int, text: unsafe extern "C" fn(Db, c_int) -> *const c_char, done: unsafe extern "C" fn(Db) -> c_int }
fn sqlite(dll: &str) -> Option<Sql> {
    use windows::{core::{PCSTR, PCWSTR}, Win32::System::LibraryLoader::*};
    unsafe {
        let w = sys::wide(dll);
        let m = LoadLibraryExW(PCWSTR(w.as_ptr()), None, if dll.contains('\\') { LOAD_LIBRARY_FLAGS(0) } else { LOAD_LIBRARY_SEARCH_SYSTEM32 }).ok()?;
        macro_rules! f { ($n:literal) => { std::mem::transmute(GetProcAddress(m, PCSTR(concat!($n, "\0").as_ptr()))?) } }
        Some(Sql { open: f!("sqlite3_open_v2"), close: f!("sqlite3_close"), wait: f!("sqlite3_busy_timeout"), prepare: f!("sqlite3_prepare_v2"), step: f!("sqlite3_step"), text: f!("sqlite3_column_text"), done: f!("sqlite3_finalize") })
    }
}
fn gog_rows(s: &Sql, file: &Path) -> Vec<[String; 3]> {
    const BASE: &str = "SELECT p.releaseKey, t.type, p.value FROM GamePieces p JOIN GamePieceTypes t ON t.id = p.gamePieceTypeId WHERE p.releaseKey LIKE 'gog\\_%' ESCAPE '\\' AND t.type IN ('title', 'originalTitle', 'originalImages') AND p.releaseKey IN (SELECT releaseKey FROM LibraryReleases)";
    const NO_DLC: &str = " AND p.releaseKey NOT IN (SELECT releaseKey FROM ReleaseProperties WHERE isDlc = 1 OR isVisibleInLibrary = 0)";
    let mut out = vec![];
    let Ok(f) = CString::new(file.to_string_lossy().as_bytes()) else { return out };
    unsafe {
        let mut db = std::ptr::null_mut();
        if (s.open)(f.as_ptr(), &mut db, 1, std::ptr::null()) == 0 { // только чтение
            (s.wait)(db, 1500);
            for q in [format!("{BASE}{NO_DLC}"), BASE.to_string()] {
                let (Ok(q), mut st) = (CString::new(q), std::ptr::null_mut()) else { continue };
                if (s.prepare)(db, q.as_ptr(), -1, &mut st, std::ptr::null_mut()) != 0 { continue }
                while (s.step)(st) == 100 { out.push([0, 1, 2].map(|i| { let p = (s.text)(st, i); if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() } })) }
                (s.done)(st);
                break;
            }
        }
        (s.close)(db);
    }
    out
}
fn gog_from(rows: Vec<[String; 3]>, installed: &HashSet<String>) -> Vec<Value> {
    let mut m: HashMap<String, (String, Option<String>)> = HashMap::new();
    for [k, t, v] in rows {
        let Some(id) = k.strip_prefix("gog_").filter(|i| i.chars().all(|c| c.is_ascii_digit())) else { continue };
        let j: Value = serde_json::from_str(&v).unwrap_or(Value::Null);
        let e = m.entry(id.into()).or_default();
        if t == "originalImages" { e.1 = ["background", "verticalCover"].iter().find_map(|n| j[n].as_str()).filter(|u| u.starts_with("https://")).map(String::from) }
        else if let Some(n) = j["title"].as_str() { if e.0.is_empty() || t == "title" { e.0 = n.into() } }
    }
    m.into_iter().filter(|(id, g)| !g.0.is_empty() && !installed.contains(id)).map(|(id, g)| json!({ "id": format!("gog:{id}"), "name": g.0, "source": "gog", "installed": false, "ready": false, "dir": "", "last": 0, "cover": g.1, "run": format!("goggalaxy://openGameView/{id}") })).collect()
}
pub fn gog(base: &Path, installed: &HashSet<String>) -> Vec<Value> {
    let f = base.join(r"GOG.com\Galaxy\storage\galaxy-2.0.db");
    if !f.is_file() { return vec![] }
    sqlite("winsqlite3.dll").map(|s| gog_from(gog_rows(&s, &f), installed)).unwrap_or_default()
}

// ---------- остальные лаунчеры: установленные игры из реестра ----------
const SHOPS: [(&str, &str); 4] = [("Blizzard Entertainment", "Battle.net"), ("Electronic Arts", "EA"), ("Riot Games", "Riot Games"), ("Rockstar Games", "Rockstar Games")];
fn is_launcher(n: &str) -> bool { let n = n.to_lowercase(); ["battle.net", "ea app", "origin", "riot client", "vanguard", "launcher", "social club", "redistributable", "anticheat", "anti-cheat", "ubisoft connect", "uplay"].iter().any(|x| n.contains(x)) }
pub fn others() -> Vec<Value> {
    let lm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut out: Vec<Value> = vec![];
    let title = |id: &str| -> Option<String> { [KEY_WOW64_32KEY, KEY_WOW64_64KEY].into_iter().find_map(|w| lm.open_subkey_with_flags(format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Uplay Install {id}"), KEY_READ | w).and_then(|k| k.get_value("DisplayName")).ok()) };
    if let Ok(k) = lm.open_subkey_with_flags(r"SOFTWARE\Ubisoft\Launcher\Installs", KEY_READ | KEY_WOW64_32KEY) {
        for id in k.enum_keys().flatten() {
            let dir: String = k.open_subkey_with_flags(&id, KEY_READ | KEY_WOW64_32KEY).and_then(|g| g.get_value("InstallDir")).unwrap_or_default();
            let dir = PathBuf::from(dir.replace('/', "\\"));
            if !dir.is_dir() { continue }
            let Some(name) = title(&id).or_else(|| dir.file_name().map(|n| n.to_string_lossy().into_owned())) else { continue };
            out.push(json!({ "id": format!("ubi:{id}"), "name": name, "source": "other", "shop": "Ubisoft Connect", "installed": true, "ready": true, "dir": dir, "last": 0, "run": format!("uplay://launch/{id}/0") }));
        }
    }
    for (root, w) in [(&lm, KEY_WOW64_32KEY), (&lm, KEY_WOW64_64KEY), (&RegKey::predef(HKEY_CURRENT_USER), KEY_WOW64_64KEY)] {
        let Ok(k) = root.open_subkey_with_flags(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", KEY_READ | w) else { continue };
        for id in k.enum_keys().flatten() {
            let Ok(g) = k.open_subkey_with_flags(&id, KEY_READ | w) else { continue };
            let s = |n: &str| g.get_value::<String, _>(n).unwrap_or_default();
            let (name, by) = (s("DisplayName"), s("Publisher"));
            let Some(shop) = SHOPS.iter().find(|x| by.to_lowercase().starts_with(&x.0.to_lowercase())).map(|x| x.1) else { continue };
            if name.is_empty() || is_launcher(&name) || id.starts_with("Steam App") { continue }
            let icon = s("DisplayIcon");
            let exe = icon.trim_matches('"').split(".exe").next().map(|p| format!("{}.exe", p.trim_matches('"'))).unwrap_or_default();
            let dir = PathBuf::from(s("InstallLocation").trim_matches('"').trim_end_matches('\\').to_string());
            if !Path::new(&exe).is_file() || !dir.is_dir() || !sys::inside(Path::new(&exe), &dir) || out.iter().any(|o| o["name"] == name.as_str()) { continue }
            out.push(json!({ "id": format!("app:{id}"), "name": name, "source": "other", "shop": shop, "installed": true, "ready": true, "dir": dir, "exe": exe, "last": 0, "run": exe }));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn kv(keys: &mut Vec<&'static str>, table: bool, name: &str, kind: &str) -> Vec<u8> {
        let mut o = vec![];
        let mut k = |o: &mut Vec<u8>, t: u8, n: &'static str| { o.push(t); if table { let i = keys.iter().position(|x| *x == n).unwrap_or_else(|| { keys.push(n); keys.len() - 1 }); o.extend((i as u32).to_le_bytes()) } else { o.extend(n.as_bytes()); o.push(0) } };
        k(&mut o, 0, "appinfo"); k(&mut o, 2, "appid"); o.extend(7u32.to_le_bytes());
        k(&mut o, 0, "extended"); k(&mut o, 1, "name"); o.extend(b"wrong\0"); o.push(8);
        k(&mut o, 0, "common"); k(&mut o, 1, "name"); o.extend(name.as_bytes()); o.push(0); k(&mut o, 1, "type"); o.extend(kind.as_bytes()); o.push(0); o.push(8);
        o.push(8); o.push(8);
        o
    }
    const APPS: [(u32, &str, &str, u32); 3] = [(730, "Counter-Strike 2", "Game", 1), (945360, "Among Us", "game", 1), (1391110, "Runtime", "Tool", 4)];
    fn expect(o: &HashMap<u32, Option<String>>) { assert_eq!(o[&730].as_deref(), Some("Counter-Strike 2")); assert_eq!(o[&945360].as_deref(), Some("Among Us")); assert_eq!(o[&1391110], None) }
    fn want() -> HashSet<u32> { APPS.iter().map(|a| a.0).collect() }
    #[test] fn old_steam_file() {
        for v in [0x27u8, 0x28, 0x29] {
            let (mut keys, mut body) = (vec![], vec![]);
            for (id, n, t, _) in APPS { let b = kv(&mut keys, v == 0x29, n, t); let skip = if v == 0x27 { 40 } else { 60 }; body.extend(id.to_le_bytes()); body.extend(((skip + b.len()) as u32).to_le_bytes()); body.extend(vec![1u8; skip]); body.extend(b) }
            body.extend(0u32.to_le_bytes());
            let mut f = vec![v, 0x44, 0x56, 7, 1, 0, 0, 0];
            if v == 0x29 { f.extend(((16 + body.len()) as i64).to_le_bytes()) }
            f.extend(body);
            if v == 0x29 { f.extend((keys.len() as u32).to_le_bytes()); for k in keys { f.extend(k.as_bytes()); f.push(0) } }
            let mut o = HashMap::new(); single(&f, &want(), &mut o).unwrap(); expect(&o);
        }
    }
    #[test] fn new_steam_shards() {
        let (mut keys, mut index, mut data) = (vec![], vec![], vec![]);
        for (id, n, t, flag) in APPS {
            let mut b = vec![9u8; 20]; b.extend(kv(&mut keys, true, n, t));
            let extra = 2usize; // у каждой игры своё число дополнений: длина записи разная
            let mut rec = vec![]; rec.extend(1u32.to_le_bytes()); rec.extend(2u32.to_le_bytes()); rec.extend([0; 8]); rec.push(0); rec.extend([3; 20]); rec.extend((flag as u32).to_le_bytes()); rec.extend([0; 4]); rec.push(0); rec.extend((extra as u32).to_le_bytes()); rec.extend(vec![5; extra * 4]); rec.extend([0; 13]); rec.extend(b"RU\0");
            for x in [id, data.len() as u32, b.len() as u32, rec.len() as u32] { index.extend(x.to_le_bytes()) } index.extend(rec); data.extend(b);
        }
        let mut table = vec![]; for k in &keys { table.extend(k.as_bytes()); table.push(0) }
        let mut f = vec![]; for x in [0x0756442Au32, 1, 0, 256, 3, index.len() as u32, keys.len() as u32, table.len() as u32, data.len() as u32, 0, 0] { f.extend(x.to_le_bytes()) }
        f.extend(index); f.extend(table); f.extend(data);
        let mut o = HashMap::new(); shard(&f, &want(), &mut o).unwrap(); expect(&o);
        for cut in (0..f.len()).step_by(7) { let _ = shard(&f[..cut], &want(), &mut HashMap::new()); } // обрезанный файл не роняет программу
        assert_eq!(shard_of(0), 0);
    }
    #[test] fn steam_play_times() { assert_eq!(played(r#""UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" { "730" { "LastPlayed" "1700000000" "Playtime" "5" } "10" { "x" { "LastPlayed" "1" } } } } } } "streaming" { "9" { "LastPlayed" "3" } } }"#), vec![(730, 1700000000)]);
        assert_eq!(field(r#""a" { "apps" { "730" { "Playtime" "5400" "Playtime2wks" "90" } } }"#, "Playtime"), vec![(730, 5400)]); }
    #[test] fn epic_catalog() {
        use base64::Engine;
        let c = json!([{ "id": "i1", "namespace": "n1", "title": "Игра", "categories": [{ "path": "public" }, { "path": "games" }], "releaseInfo": [{ "appId": "App1" }], "keyImages": [{ "type": "DieselGameBox", "url": "https://cdn1.epicgames.com/a.jpg" }] },
            { "id": "i2", "namespace": "n1", "title": "Дополнение", "categories": [{ "path": "games" }], "mainGameItem": { "id": "i1" }, "releaseInfo": [{ "appId": "Dlc" }] }, { "id": "i3", "namespace": "n", "title": "Движок", "categories": [{ "path": "engines" }], "releaseInfo": [{ "appId": "UE" }] },
            { "id": "i4", "namespace": "n4", "title": "Уже стоит", "categories": [{ "path": "games" }], "releaseInfo": [{ "appId": "Have" }] }]).to_string();
        let v = epic_from(base64::engine::general_purpose::STANDARD.encode(c).as_bytes(), &HashSet::from(["Have".into()]));
        assert_eq!(v.len(), 1); assert_eq!(v[0]["run"], "com.epicgames.launcher://apps/n1%3Ai1%3AApp1?action=install"); assert_eq!(v[0]["cover"], "https://cdn1.epicgames.com/a.jpg");
        assert!(epic_from(b"not base64!", &HashSet::new()).is_empty());
    }
    #[test] fn gog_library() {
        let r = |k: &str, t: &str, v: &str| [k.to_string(), t.to_string(), v.to_string()];
        let v = gog_from(vec![r("gog_1", "originalTitle", r#"{"title":"Old"}"#), r("gog_1", "title", r#"{"title":"Ведьмак"}"#), r("gog_1", "originalImages", r#"{"background":"https://images.gog.com/x.jpg"}"#), r("gog_2", "title", r#"{"title":"Стоит"}"#), r("steam_3", "title", r#"{"title":"Чужая"}"#)], &HashSet::from(["2".into()]));
        assert_eq!(v.len(), 1); assert_eq!(v[0]["name"], "Ведьмак"); assert_eq!(v[0]["run"], "goggalaxy://openGameView/1");
        // настоящая база, если рядом лежит sqlite
        if let (Ok(dll), Ok(db)) = (std::env::var("SQLITE_DLL"), std::env::var("GOG_DB")) { let s = sqlite(&dll).expect("sqlite"); let v = gog_from(gog_rows(&s, Path::new(&db)), &HashSet::new()); assert_eq!(v.iter().map(|g| g["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Готика"]); eprintln!("sqlite проверен") }
    }
    #[test] fn store_traits() {
        let s = |t: u8, k: &str| [&[t][..], k.as_bytes(), &[0]].concat(); let n = |k: &str, v: u32| [s(2, k), v.to_le_bytes().to_vec()].concat();
        let pack = |sup: Option<&str>| [s(0, "appinfo"), n("appid", 5), s(0, "common"), s(1, "name"), b"PvZ\0".to_vec(), s(1, "type"), b"game\0".to_vec(), sup.map(|v| [s(1, "controller_support"), v.as_bytes().to_vec(), vec![0]].concat()).unwrap_or_default(), s(0, "store_tags"), n("0", 1645), n("1", 9), vec![8], vec![8], s(0, "extended"), s(0, "store_tags"), n("0", 7), vec![8, 8, 8, 8]].concat();
        let t = read_traits(&pack(None), None); assert_eq!((t.support.as_str(), t.tags), ("", vec![1645, 9])); assert_eq!(read_traits(&pack(Some("full")), None).support, "full");
        let f = pack(Some("full")); for c in 0..f.len() { let _ = read_traits(&f[..c], None); }
    }
}
