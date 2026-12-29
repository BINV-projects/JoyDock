//! Геймпад в играх, которые его не понимают: стики и кнопки превращаются в мышь и клавиатуру.
//! Понимает ли игра геймпад, для Steam написано в базе самого Steam, для остальных видно по файлам игры.
use crate::{config, games::steam_root, library, pad};
use serde_json::{json, Value};
use std::{collections::HashMap, fs, io::Read, path::Path, sync::{atomic::Ordering::Relaxed, Mutex}};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stick { Cursor, Wheel, Look, Wasd, Arrows }
#[derive(Clone, PartialEq, Debug)]
pub struct Layout { pub kind: &'static str, pub ls: Stick, pub rs: Stick, pub map: [String; 22] }

/// Что JoyDock решил сам. kind пустой — игра справится без него
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Auto { pub kind: &'static str, pub why: &'static str, pub guard: bool }
static KNOWN: Mutex<Option<HashMap<String, Auto>>> = Mutex::new(None);

// последние шесть — правый и левый лепесток, вторая пара, две дополнительные кнопки
// порядок: A B X Y LB RB LT RT Вид Меню L3 R3 вверх вниз влево вправо
const POINT: [&str; 22] = ["left", "right", "space", "enter", "wheelup", "wheeldown", "precise", "left", "tab", "esc", "none", "middle", "up", "down", "arrowleft", "arrowright", "enter", "middle", "none", "none", "none", "none"];
const LOOK: [&str; 22] = ["space", "ctrl", "e", "wheeldown", "q", "r", "right", "left", "tab", "esc", "shift", "f", "1", "2", "3", "4", "space", "ctrl", "none", "none", "none", "none"];
const KEYS: [&str; 22] = ["space", "x", "z", "c", "shift", "ctrl", "a", "enter", "tab", "esc", "none", "none", "up", "down", "arrowleft", "arrowright", "space", "x", "none", "none", "none", "none"];
fn base(kind: &str) -> Option<(&'static str, Stick, Stick, &'static [&'static str; 22])> {
    match kind { "point" => Some(("point", Stick::Cursor, Stick::Wheel, &POINT)), "look" => Some(("look", Stick::Wasd, Stick::Look, &LOOK)), "keys" => Some(("keys", Stick::Arrows, Stick::Cursor, &KEYS)), _ => None }
}
pub fn title(kind: &str) -> &'static str { match kind { "point" => "Курсор и клик", "look" => "Ходьба и обзор", "keys" => "Стрелки и кнопки", _ => "Игра понимает геймпад сама" } }

/// Готовые кнопки для игр, где обычная раскладка не подходит
fn preset(id: &str, kind: &str) -> Option<&'static [&'static str; 22]> {
    // The Long Drive: X подобрать и сесть в машину, Y использовать, вверх зажигание, вниз фары
    const LONG_DRIVE: [&str; 22] = ["space", "ctrl", "f", "e", "q", "r", "right", "left", "tab", "esc", "shift", "middle", "i", "l", "1", "2", "space", "ctrl", "none", "none", "none", "none"];
    match (id, kind) { ("steam:1017180", "look") => Some(&LONG_DRIVE), _ => None }
}
fn build(id: &str, kind: &str, own: &Value) -> Option<Layout> {
    let (kind, ls, rs, m) = base(kind)?;
    let m = preset(id, kind).unwrap_or(m);
    let map = std::array::from_fn(|i| own[i.to_string()].as_str().unwrap_or(m[i]).to_string());
    Some(Layout { kind, ls, rs, map })
}
fn chosen(id: &str) -> (String, Value) {
    let c = config::get("play")[id].clone();
    let k = c["kind"].as_str().unwrap_or("auto").to_string();
    (k.clone(), c["map"][k.as_str()].clone())
}
/// Раскладка для игры или None, если вмешиваться не нужно
pub fn layout(id: &str) -> Option<Layout> {
    let (k, own) = chosen(id);
    if k != "auto" { return build(id, &k, &own) }
    let a = KNOWN.lock().ok()?.as_ref()?.get(id).copied()?;
    if a.guard || !config::on("playOn") { return None }
    build(id, a.kind, &own)
}

/// Метки магазина идут от главной к второстепенным, поэтому решает первая знакомая
fn kind_of(tags: &[u32]) -> &'static str {
    tags.iter().find_map(|t| match t {
        1645 | 1676 | 1741 | 1698 | 1738 | 1664 | 1666 | 9 | 11123 | 597 => Some("point"),
        1663 | 1774 | 3814 | 3839 | 1697 => Some("look"),
        1625 | 5379 | 3877 | 1628 | 3798 | 1743 => Some("keys"),
        _ => None,
    }).unwrap_or("point")
}
fn from_steam(t: &library::Traits) -> Auto { if t.support.is_empty() { Auto { kind: kind_of(&t.tags), why: "steam", guard: false } } else { Auto { kind: "", why: "steam", guard: false } } }

/// Упоминает ли файл хоть один способ читать геймпад
fn reads_pad(p: &Path) -> bool {
    const SIGNS: [&[u8]; 6] = [b"xinput1_", b"xinput9_", b"XInputGetState", b"SDL_GameController", b"SDL_OpenGamepad", b"GameInputCreate"];
    let Ok(mut f) = fs::File::open(p) else { return false };
    let (mut b, mut keep) = (vec![0u8; 1 << 20], 0);
    loop {
        let Ok(n) = f.read(&mut b[keep..]) else { return false };
        if n == 0 { return false }
        let len = keep + n;
        // быстрый отбор по редкой букве, иначе большие файлы искать долго
        for i in 0..len { if matches!(b[i], b'x' | b'X' | b'S' | b'G') { for s in SIGNS { if b[i..len].len() >= s.len() && b[i..i + s.len()].eq_ignore_ascii_case(s) { return true } } } }
        keep = len.min(32); b.copy_within(len - keep..len, 0);
    }
}
/// Движок умеет геймпад всегда, а игра на нём не обязательно: по этим файлам судить нельзя
const ENGINE: [&str; 5] = ["unityplayer.dll", "gameassembly.dll", "sdl2.dll", "sdl3.dll", "mono-2.0-bdwgc.dll"];
/// Папка игры: есть ли защита от читов и читает ли игра геймпад
fn look_inside(dir: &Path) -> (bool, bool) {
    let (mut guard, mut pad, mut left, mut bytes) = (false, false, 60, 600u64 << 20);
    let mut dirs = vec![(dir.to_path_buf(), 0)];
    while let Some((d, deep)) = dirs.pop() {
        for f in fs::read_dir(&d).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().to_lowercase();
            if ["easyanticheat", "battleye", "beservice", "punkbuster", "faceit", "vanguard", "anticheat", "xigncode", "gameguard", "equ8"].iter().any(|g| n.contains(g)) { guard = true }
            let Ok(m) = f.metadata() else { continue };
            if m.is_dir() { if deep < 3 { dirs.push((f.path(), deep + 1)) } continue }
            if n.starts_with("xinput") && n.ends_with(".dll") { pad = true }
            if !pad && left > 0 && (n.ends_with(".exe") || n.ends_with(".dll")) && !ENGINE.contains(&n.as_str()) && !n.contains("unins") && !n.contains("redist") && m.len() < bytes { left -= 1; bytes -= m.len(); pad = reads_pad(&f.path()) }
        }
    }
    (guard, pad)
}

/// Разобраться с игрой один раз. Долго: вызывать не из потока геймпада
pub fn learn(id: &str, dir: &Path) -> Auto {
    if let Some(a) = KNOWN.lock().ok().and_then(|k| k.as_ref().and_then(|k| k.get(id).copied())) { return a }
    let steam = id.strip_prefix("steam:").and_then(|n| n.parse().ok()).and_then(|n| library::traits(&steam_root()?, n));
    let real = !dir.as_os_str().is_empty() && dir.is_dir();
    let (guard, pad_) = if real && steam.as_ref().is_none_or(|t| t.support.is_empty()) { look_inside(dir) } else { (false, false) };
    let mut a = match &steam { Some(t) => from_steam(t), None if pad_ || !real => Auto { kind: "", why: "files", guard: false }, None => Auto { kind: "point", why: "files", guard: false } };
    // в сетевых соревновательных играх сами ничего не включаем
    a.guard = guard || id.starts_with("riot");
    if real || steam.is_some() { if let Ok(mut k) = KNOWN.lock() { k.get_or_insert_with(HashMap::new).insert(id.into(), a); } }
    pad::RECHECK.store(true, Relaxed);
    a
}
/// Про игру не из Steam точно не известно, понимает ли она геймпад: один раз подсказываем, где это включить
pub fn hint(id: &str) {
    let unsure = KNOWN.lock().ok().and_then(|k| k.as_ref().and_then(|k| k.get(id).copied())).is_some_and(|a| a.kind.is_empty() && a.why == "files");
    if !unsure || chosen(id).0 != "auto" || !config::on("playOn") || config::get("playTold")[id] == true { return }
    if let Value::Object(p) = json!({ "playTold": { id: true } }) { config::patch(&p) }
    crate::hud::toast("Игра не слышит геймпад? Откройте оверлей и выберите «Управление геймпадом»");
}
pub fn info(id: &str, dir: &Path) -> Value {
    let a = learn(id, dir);
    let (k, _) = chosen(id);
    let l = layout(id);
    json!({ "choice": k, "auto": a.kind, "guard": a.guard, "on": l.is_some(), "kind": l.as_ref().map(|l| l.kind), "map": l.map(|l| l.map) })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn picks_a_layout() {
        assert_eq!(kind_of(&[1645, 9, 1663]), "point"); assert_eq!(kind_of(&[19, 1663, 9]), "look"); assert_eq!(kind_of(&[492, 1625]), "keys"); assert_eq!(kind_of(&[]), "point");
        let t = |s: &str| library::Traits { support: s.into(), tags: vec![1645] };
        assert_eq!(from_steam(&t("full")).kind, ""); assert_eq!(from_steam(&t("")).kind, "point");
        let l = build("x", "look", &json!({ "0": "f" })).unwrap(); assert_eq!((l.map[0].as_str(), l.map[7].as_str(), l.ls), ("f", "left", Stick::Wasd)); assert!(build("x", "off", &Value::Null).is_none());
        assert_eq!(build("steam:1017180", "look", &Value::Null).unwrap().map[2], "f");
        for m in [POINT, LOOK, KEYS, *preset("steam:1017180", "look").unwrap()] { for a in m { assert!(matches!(a, "none" | "precise" | "wheelup" | "wheeldown" | "left" | "right" | "middle") || crate::input::code(a).is_some(), "{a}") } }
    }
    #[test] fn reads_game_files() {
        let d = std::env::temp_dir().join("jdplay"); for s in ["old", "new/bin", "net/EasyAntiCheat"] { fs::create_dir_all(d.join(s)).unwrap() }
        let mut big = vec![b'x'; (1 << 20) - 5]; fs::write(d.join("old/game.exe"), &big).unwrap(); big.extend_from_slice(b"XINPUT1_3.dll\0tail"); fs::write(d.join("new/bin/game.exe"), &big).unwrap(); fs::write(d.join("net/a.exe"), b"nothing").unwrap();
        assert_eq!(look_inside(&d.join("old")), (false, false)); assert_eq!(look_inside(&d.join("new")), (false, true)); assert_eq!(look_inside(&d.join("net")), (true, false));
        assert_eq!(learn("gog:1", &d.join("old")).kind, "point"); assert_eq!(learn("gog:2", &d.join("new")).kind, ""); assert!(learn("gog:3", &d.join("net")).guard);
        if let Value::Object(p) = json!({ "playOn": true }) { config::patch(&p) }
        assert_eq!(layout("gog:1").unwrap().kind, "point"); assert!(layout("gog:2").is_none() && layout("gog:3").is_none() && layout("нет").is_none());
    }
}
