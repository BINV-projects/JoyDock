//! Настройки: один JSON-файл в %APPDATA%\JoyDock
use serde_json::{json, Map, Value};
use std::{fs, path::PathBuf, sync::Mutex};

static CFG: Mutex<Option<Value>> = Mutex::new(None);

pub fn dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let d = base.join("JoyDock");
    let _ = fs::create_dir_all(&d);
    d
}

fn defaults() -> Value {
    json!({
        "accent": "#2563eb", "wall": "night", "wallFile": "", "wallKind": "", "wallProject": "", "weKind": "", "weDesktop": false, "wallFit": "cover", "wallZoom": 100, "wallX": 50, "wallY": 50, "wallLight": 55, "bigApps": true,
        "intro": "dock", "introFile": "", "introSound": true, "introOn": true,
        "restOn": true, "restDelay": 10, "restKind": "deep", "restFile": "", "restMusic": true, "restVol": 60, "restBusy": true,
        "autostart": false, "tourDone": false, "light": true, "returnAfterGame": true, "autoUpdate": true, "updateUrl": "",
        "lang": "", "aiProvider": "", "aiModel": "gemma3:4b", "aiModels": {}, "aiUrl": "", "overlayOn": true, "freeze": {}, "shotDir": "", "videoDir": "", "dirByGame": false, "musicDir": "", "musicApps": [], "shareKeys": true, "hud": "game", "hudCorner": "tl", "hudSize": 100, "hudOpacity": 90,
        "recFps": 60, "recQuality": "mid", "recAudio": true, "recMic": false, "musicVol": 70,
        "city": null, "units": "c", "cityTime": false, "tzOffset": null,
        "deadzone": 12, "smooth": 50, "fav": {}, "players": {}, "stats": {}, "days": {}, "counts": {}, "ach": {}, "dpi": 800, "aimBtn": true, "aimForce": 60, "aimGames": {}, "padOff": {}, "aimSens": 100, "accel": 40, "scroll": 100,
        "gyroMouse": false, "gyroGames": false, "gyroSens": 100, "gyroInvert": false,
        "vibLow": 80, "vibHigh": 50, "uiVibration": true, "navVib": true, "uiSounds": true, "uiVol": 50, "menuMusic": false, "menuKind": "dawn", "menuFile": "", "menuVol": 25,
        "years": {}, "hours": {}, "yearSeen": 0, "yearSnd": 70, "frNote": false, "friendsX": [], "widOn": true, "widAlpha": 70, "widgets": [["gstat", "m"], ["ach", "m"], ["ai", "l"], ["music", "m"], ["quick", "m"]],
        "stores": { "steam": true, "epic": true, "gog": true, "other": true },
        "map": { "17": "nexttab", "18": "prevtab", "0": "left", "1": "back", "2": "keyboard", "3": "right", "4": "prevwin", "5": "nextwin", "6": "precise", "7": "left",
                 "8": "start", "9": "enter", "10": "middle", "11": "taskview", "12": "up", "13": "down", "14": "arrowleft", "15": "arrowright" },
        "boost": true, "playOn": true, "play": {}, "playTold": {}, "ext": {}, "extGame": {}, "arc": {}, "arcAuto": false, "arcLv": 0, "arcGyro": true, "arcSound": 60, "lookSens": 100, "powerWas": "", "discordId": "", "discordAuto": "", "discordRpc": true, "discordGame": true, "voice": true, "voiceCorner": "tl", "voiceTalk": false,
        "recent": {}, "extraApps": [], "padMappings": []
    })
}

fn merge(a: &mut Value, b: &Value) {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => for (k, v) in b { merge(a.entry(k.clone()).or_insert(Value::Null), v) },
        (a, b) => *a = b.clone(),
    }
}

fn with<T>(f: impl FnOnce(&mut Value) -> T) -> T {
    let mut g = CFG.lock().unwrap_or_else(|e| e.into_inner());
    let v = g.get_or_insert_with(|| {
        let mut d = defaults();
        if let Some(saved) = fs::read_to_string(dir().join("settings.json")).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) { merge(&mut d, &saved) }
        d
    });
    f(v)
}

pub fn all() -> Value { with(|v| v.clone()) }
pub fn get(k: &str) -> Value { with(|v| v[k].clone()) }
pub fn num(k: &str) -> f32 { get(k).as_f64().unwrap_or(0.0) as f32 }
pub fn on(k: &str) -> bool { get(k).as_bool().unwrap_or(false) }

pub fn patch(p: &Map<String, Value>) {
    let text = with(|v| { merge(v, &Value::Object(p.clone())); serde_json::to_string_pretty(v).unwrap_or_default() });
    // Сначала во временный файл: обрыв питания не испортит настройки
    let (tmp, dst) = (dir().join("settings.tmp"), dir().join("settings.json"));
    if fs::write(&tmp, text).is_ok() { let _ = fs::rename(tmp, dst); }
}
