//! Библиотеки Steam, Epic Games и GOG, а также обои Wallpaper Engine
use crate::{library, sys::{read, shell_open}};
use serde_json::{json, Value};
use std::{collections::HashSet, fs, path::{Path, PathBuf}};
use winreg::{enums::*, RegKey};

/// Простой разбор формата Valve: пары «ключ — значение» с любой глубины
pub fn vdf(s: &str) -> Vec<(String, String)> {
    let (mut out, mut key, mut it) = (vec![], None::<String>, s.chars());
    while let Some(c) = it.next() {
        match c {
            '"' => {
                let mut t = String::new();
                while let Some(c) = it.next() { match c { '"' => break, '\\' => t.extend(it.next()), c => t.push(c) } }
                match key.take() { Some(k) => out.push((k, t)), None => key = Some(t) }
            }
            '{' | '}' => key = None,
            _ => {}
        }
    }
    out
}
pub fn val<'a>(v: &'a [(String, String)], k: &str) -> Option<&'a str> { v.iter().find(|p| p.0.eq_ignore_ascii_case(k)).map(|p| p.1.as_str()) }

pub fn steam_root() -> Option<PathBuf> {
    let p: String = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam").ok()?.get_value("SteamPath").ok()?;
    Some(PathBuf::from(p.replace('/', "\\")))
}
pub fn steam_libs() -> Vec<PathBuf> {
    let Some(root) = steam_root() else { return vec![] };
    let mut l = vec![root.clone()];
    if let Some(t) = read(root.join("steamapps").join("libraryfolders.vdf")) {
        for (k, v) in vdf(&t) { if k == "path" { let p = PathBuf::from(v); if !l.iter().any(|x| x.to_string_lossy().eq_ignore_ascii_case(&p.to_string_lossy())) { l.push(p) } } }
    }
    l
}

/// Обложка: новые версии Steam кладут файлы в подпапки, старые — рядом
fn steam_cover(root: &Path, id: &str) -> Option<PathBuf> { steam_image(root, id, &["library_header.jpg", "header.jpg", "library_600x900.jpg"]) }
/// Широкая картинка игры для фона загрузки
pub fn steam_art(root: &Path, id: &str) -> String {
    steam_image(root, id, &["library_hero.jpg"]).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/library_hero.jpg"))
}
fn steam_image(root: &Path, id: &str, names: &[&str]) -> Option<PathBuf> {
    let cache = root.join("appcache").join("librarycache");
    for n in names {
        let old = cache.join(format!("{id}_{n}"));
        if old.is_file() { return Some(old) }
        let d = cache.join(id);
        if d.join(n).is_file() { return Some(d.join(n)) }
        for s in fs::read_dir(&d).into_iter().flatten().flatten() { let p = s.path().join(n); if p.is_file() { return Some(p) } }
    }
    None
}

fn steam() -> Vec<Value> {
    let Some(root) = steam_root() else { return vec![] };
    let mut out = vec![];
    for lib in steam_libs() {
        for f in fs::read_dir(lib.join("steamapps")).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().into_owned();
            if !n.starts_with("appmanifest_") || !n.ends_with(".acf") { continue }
            let Some(v) = read(f.path()).map(|t| vdf(&t)) else { continue };
            let (Some(id), Some(name), Some(dir)) = (val(&v, "appid"), val(&v, "name"), val(&v, "installdir")) else { continue };
            let l = name.to_lowercase();
            if id == "228980" || id == "431960" || l.contains("redistributable") || l.starts_with("proton") || l.starts_with("steam linux runtime") || l == "steamvr" { continue }
            let ready = val(&v, "StateFlags").and_then(|s| s.parse::<u32>().ok()).is_some_and(|f| f & 4 != 0);
            out.push(json!({ "id": format!("steam:{id}"), "name": name, "source": "steam", "ready": ready, "dir": lib.join("steamapps").join("common").join(dir),
                "installed": true, "cover": steam_cover(&root, id).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/header.jpg")), "last": val(&v, "LastPlayed").and_then(|s| s.parse::<u64>().ok()).unwrap_or(0), "run": format!("steam://rungameid/{id}") }));
        }
    }
    out
}

fn program_data() -> PathBuf { std::env::var_os("ProgramData").map(PathBuf::from).unwrap_or_else(|| r"C:\ProgramData".into()) }
fn epic() -> Vec<Value> {
    let base = program_data();
    let mut out = vec![];
    for f in fs::read_dir(base.join(r"Epic\EpicGamesLauncher\Data\Manifests")).into_iter().flatten().flatten() {
        if f.path().extension().is_none_or(|e| e != "item") { continue }
        let Some(j) = read(f.path()).and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
        let s = |k: &str| j[k].as_str().unwrap_or("").to_string();
        if !j["AppCategories"].as_array().is_some_and(|a| a.iter().any(|c| c == "games")) || s("AppName").is_empty() { continue }
        let (app, main) = (s("AppName"), s("MainGameAppName"));
        if !main.is_empty() && main != app { continue } // дополнения
        let dir = PathBuf::from(s("InstallLocation"));
        out.push(json!({ "id": format!("epic:{app}"), "name": s("DisplayName"), "source": "epic", "installed": true, "ready": !j["bIsIncompleteInstall"].as_bool().unwrap_or(false), "exe": dir.join(s("LaunchExecutable")), "dir": dir, "last": 0,
            "run": format!("com.epicgames.launcher://apps/{}%3A{}%3A{app}?action=launch&silent=true", s("CatalogNamespace"), s("CatalogItemId")) }));
    }
    out
}

fn gog() -> Vec<Value> {
    let Ok(k) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(r"SOFTWARE\GOG.com\Games", KEY_READ | KEY_WOW64_32KEY) else { return vec![] };
    k.enum_keys().flatten().filter_map(|id| {
        let g = k.open_subkey_with_flags(&id, KEY_READ | KEY_WOW64_32KEY).ok()?;
        let s = |n: &str| g.get_value::<String, _>(n).unwrap_or_default();
        if !s("dependsOn").is_empty() || s("exe").is_empty() { return None }
        Some(json!({ "id": format!("gog:{id}"), "name": s("gameName"), "source": "gog", "installed": true, "ready": Path::new(&s("exe")).is_file(), "dir": s("path"), "exe": s("exe"), "args": s("launchParam"), "last": 0, "run": s("exe") }))
    }).collect()
}

pub fn list() -> Vec<Value> {
    let st = crate::config::get("stores");
    let on = |k: &str| st[k].as_bool().unwrap_or(true);
    let mut v = vec![];
    // сначала установленные, затем остальное, что куплено
    let ids = |l: &[Value], p: &str| -> HashSet<String> { l.iter().filter_map(|g| g["id"].as_str()?.strip_prefix(p).map(String::from)).collect() };
    if on("steam") { let mut l = steam(); let have = ids(&l, "steam:").iter().filter_map(|i| i.parse().ok()).collect(); if let Some(r) = steam_root() { let soft = library::programs(&r, &have); for g in &mut l { if g["id"].as_str().and_then(|i| i.strip_prefix("steam:")?.parse().ok()).is_some_and(|i: u32| soft.contains(&i)) { g["app"] = true.into() } } } v.extend(l); if let Some(r) = steam_root() { v.extend(library::steam(&have, |id| steam_cover(&r, id))) } }
    if on("epic") { let l = epic(); let have = ids(&l, "epic:"); v.extend(l); v.extend(library::epic(&program_data(), &have)) }
    if on("gog") { let l = gog(); let have = ids(&l, "gog:"); v.extend(l); v.extend(library::gog(&program_data(), &have)) }
    if on("other") { v.extend(library::others()) }
    let recent = crate::config::get("recent");
    for g in &mut v {
        let t = recent[g["id"].as_str().unwrap_or("")].as_u64().unwrap_or(0).max(g["last"].as_u64().unwrap_or(0));
        g["last"] = t.into();
    }
    v.sort_by_cached_key(|g| (g["installed"] == false, g["name"].as_str().unwrap_or("").to_lowercase()));
    v
}

pub fn launch(g: &Value) -> bool {
    let s = |k: &str| g[k].as_str().unwrap_or("");
    shell_open(s("run"), s("args"), if s("source") == "gog" || s("id").starts_with("app:") { s("dir") } else { "" })
}

/// Браузеры, которые сами зарегистрировались в Windows
pub fn browsers() -> Vec<Value> {
    let cu = RegKey::predef(HKEY_CURRENT_USER);
    let chosen: String = cu.open_subkey(r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice").and_then(|k| k.get_value("ProgId")).unwrap_or_default();
    let mut out: Vec<Value> = vec![];
    for root in [cu, RegKey::predef(HKEY_LOCAL_MACHINE)] {
        let Ok(k) = root.open_subkey(r"SOFTWARE\Clients\StartMenuInternet") else { continue };
        for id in k.enum_keys().flatten() {
            if id.eq_ignore_ascii_case("iexplore.exe") { continue }
            let Ok(b) = k.open_subkey(&id) else { continue };
            let cmd: String = b.open_subkey(r"shell\open\command").and_then(|c| c.get_value("")).unwrap_or_default();
            let exe = exe_of(&cmd);
            if exe.is_empty() || !Path::new(&exe).is_file() || out.iter().any(|o| o["id"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(&exe))) { continue }
            let name = b.get_value::<String, _>("").ok().filter(|n| !n.is_empty()).unwrap_or(id);
            let prog: String = b.open_subkey(r"Capabilities\URLAssociations").and_then(|c| c.get_value("https")).unwrap_or_default();
            out.push(json!({ "name": name, "id": exe, "file": true, "main": !prog.is_empty() && prog == chosen }));
        }
    }
    out.sort_by_key(|b| (b["main"] != true, b["name"].as_str().unwrap_or("").to_lowercase()));
    out
}
/// Путь к программе из командной строки реестра
fn exe_of(cmd: &str) -> String {
    let c = cmd.trim();
    if let Some(r) = c.strip_prefix('"') { return r.split('"').next().unwrap_or("").into() }
    match c.to_lowercase().find(".exe") { Some(i) => c[..i + 4].into(), None => c.into() }
}

// ---------- Wallpaper Engine ----------
pub fn wallpapers() -> Value {
    let mut exe = None;
    let mut items = vec![];
    for lib in steam_libs() {
        let a = lib.join("steamapps");
        let e = a.join(r"common\wallpaper_engine");
        for n in ["wallpaper64.exe", "wallpaper32.exe"] { if exe.is_none() && e.join(n).is_file() { exe = Some(e.join(n)) } }
        for d in [a.join(r"workshop\content\431960"), e.join(r"projects\defaultprojects"), e.join(r"projects\myprojects")] {
            for f in fs::read_dir(d).into_iter().flatten().flatten() {
                let p = f.path();
                let Some(j) = read(p.join("project.json")).and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok()) else { continue };
                let kind = j["type"].as_str().unwrap_or("").to_lowercase();
                let file = |k: &str| j[k].as_str().map(|n| p.join(n)).filter(|p| p.is_file());
                items.push(json!({ "title": j["title"].as_str().unwrap_or("Без названия"), "kind": kind, "project": p.join("project.json"), "preview": file("preview"),
                    "video": if kind == "video" { file("file") } else { None } }));
            }
        }
    }
    json!({ "exe": exe, "items": items })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn browser_path() {
        assert_eq!(exe_of("\"C:\\A B\\chrome.exe\" --x"), "C:\\A B\\chrome.exe");
        assert_eq!(exe_of("C:\\A B\\fox.exe -url"), "C:\\A B\\fox.exe");
    }
    #[test] fn valve_format() {
        let v = vdf("\"AppState\"\n{\n \"appid\" \"10\"\n \"name\" \"A \\\"B\\\"\"\n \"UserConfig\" { \"name\" \"x\" }\n}");
        assert_eq!(val(&v, "AppID"), Some("10"));
        assert_eq!(val(&v, "name"), Some("A \"B\""));
    }
    #[test] fn inside_only_own_folder() {
        use crate::sys::inside;
        assert!(inside(Path::new(r"C:\Games\Hades\bin\h.exe"), Path::new("c:/games/hades/")));
        assert!(!inside(Path::new(r"C:\Games\Hades2\h.exe"), Path::new(r"C:\Games\Hades")));
        assert!(!inside(Path::new(r"C:\a.exe"), Path::new("")));
    }
}
