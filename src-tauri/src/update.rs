//! Обновления по воздуху: файл latest.json на вашем сервере, проверка SHA-256, тихая установка
use crate::{config, pad};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, io::Read, path::PathBuf, sync::{Arc, Mutex}, time::Duration};
use tauri::{AppHandle, Emitter};

static STATE: Mutex<Option<Value>> = Mutex::new(None);
static BUSY: Mutex<()> = Mutex::new(());
const MAX: u64 = 300 << 20;

pub struct Found { pub version: String, pub notes: String, pub sha: String }

/// Папка на сервере, где лежат latest.json и JoyDock-Setup.exe: вшитая при сборке (server.txt) или из настроек
fn server() -> Option<String> {
    let s = config::get("updateUrl").as_str().unwrap_or("").trim().to_string();
    base(if s.is_empty() { include_str!("server.txt") } else { &s })
}
fn base(s: &str) -> Option<String> {
    let s = s.trim().trim_end_matches("latest.json").trim_end_matches('/');
    let s = if s.contains("://") { s.to_string() } else { format!("https://{s}") };
    let host = s.strip_prefix("https://")?.split('/').next()?;
    if !host.contains('.') || s.contains([' ', '?', '#', '@']) { return None }
    // любая ссылка на репозиторий или релиз GitHub ведёт к файлам последнего релиза
    if host.eq_ignore_ascii_case("github.com") {
        let mut p = s["https://".len()..].split('/').skip(1);
        if let (Some(owner), Some(repo)) = (p.next().filter(|x| !x.is_empty()), p.next().filter(|x| !x.is_empty())) { return Some(format!("https://github.com/{owner}/{}/releases/latest/download", repo.trim_end_matches(".git"))) }
        return None;
    }
    Some(s)
}

fn version(s: &str) -> Option<[u32; 3]> {
    let mut p = s.trim().trim_start_matches(['v', 'V']).split('.').map(|x| x.parse::<u32>());
    match (p.next(), p.next(), p.next(), p.next()) { (Some(Ok(a)), Some(Ok(b)), Some(Ok(c)), None) => Some([a, b, c]), _ => None }
}

/// Стоит ли ставить то, что предлагает сервер, поверх текущей версии
pub fn choose(r: &Value, current: &str) -> Result<Option<Found>, String> {
    let v = r["version"].as_str().unwrap_or("");
    let (new, cur) = (version(v).ok_or("В latest.json непонятный номер версии")?, version(current).ok_or("версия")?);
    if new <= cur { return Ok(None) }
    let sha = r["sha256"].as_str().filter(|d| d.len() == 64 && d.chars().all(|c| c.is_ascii_hexdigit())).ok_or("В latest.json нет контрольной суммы")?;
    Ok(Some(Found { version: v.trim_start_matches(['v', 'V']).into(), notes: r["notes"].as_str().unwrap_or("").chars().take(1500).collect(), sha: sha.to_lowercase() }))
}

pub fn state() -> Value { STATE.lock().ok().and_then(|s| s.clone()).unwrap_or(json!({ "status": if server().is_some() { "idle" } else { "off" } })) }
fn put(app: &AppHandle, v: Value) -> Value { if let Ok(mut s) = STATE.lock() { *s = Some(v.clone()) } let _ = app.emit("update", &v); v }
fn folder() -> PathBuf { let d = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("JoyDock").join("update"); let _ = fs::create_dir_all(&d); d }

pub fn check(app: &AppHandle) -> Value {
    let Ok(_one) = BUSY.try_lock() else { return state() };
    let Some(url) = server() else { return put(app, json!({ "status": "off" })) };
    if state()["status"] == "ready" { return state() }
    put(app, json!({ "status": "checking" }));
    match fetch(app, &url) { Ok(v) => put(app, v), Err(e) => put(app, json!({ "status": "error", "error": e })) }
}

fn fetch(app: &AppHandle, url: &str) -> Result<Value, String> {
    let net = |e: ureq::Error| match e { ureq::Error::Status(404, _) => "На сервере нет latest.json или установщика".to_string(), ureq::Error::Status(c, _) => format!("Сервер обновлений ответил ошибкой {c}"), _ => "Нет связи с сервером обновлений".into() };
    let http = ureq::AgentBuilder::new().tls_connector(Arc::new(native_tls::TlsConnector::new().map_err(|e| e.to_string())?)).https_only(true).timeout_connect(Duration::from_secs(15)).timeout_read(Duration::from_secs(30))
        .user_agent(concat!("JoyDock/", env!("CARGO_PKG_VERSION"))).build();
    let r: Value = http.get(&format!("{url}/latest.json")).call().map_err(net)?.into_json().map_err(|_| "По этой ссылке нет файла latest.json. Проверьте адрес сервера обновлений")?;
    // номер приложения Discord можно раздать всем через latest.json, без новой сборки
    if let Some(d) = r["discord"].as_str().filter(|d| crate::discord::ok_id(d) && config::get("discordAuto") != *d) { if let Value::Object(p) = json!({ "discordAuto": d }) { config::patch(&p) } }
    let Some(f) = choose(&r, env!("CARGO_PKG_VERSION"))? else { return Ok(json!({ "status": "latest" })) };

    let res = http.get(&format!("{url}/JoyDock-Setup.exe")).call().map_err(net)?;
    let total: u64 = res.header("Content-Length").and_then(|s| s.parse().ok()).unwrap_or(0);
    let (mut body, mut data, mut buf, mut shown) = (res.into_reader().take(MAX), Vec::new(), vec![0u8; 64 << 10], 101);
    loop {
        let n = body.read(&mut buf).map_err(|_| "Загрузка прервалась")?;
        if n == 0 { break }
        data.extend_from_slice(&buf[..n]);
        let p = if total > 0 { data.len() as u64 * 100 / total } else { 0 };
        if p != shown { shown = p; put(app, json!({ "status": "loading", "version": f.version, "percent": p })); }
    }
    let sum: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
    if sum != f.sha { return Err("Файл повреждён: контрольная сумма не совпала".into()) }
    let file = folder().join("JoyDock-Setup.exe");
    fs::write(&file, &data).map_err(|e| format!("Не удалось сохранить обновление: {e}"))?;
    Ok(json!({ "status": "ready", "version": f.version, "notes": f.notes, "sha": f.sha }))
}

/// Установщик сам дождётся закрытия, заменит файлы и снова откроет JoyDock
pub fn install(app: &AppHandle) -> Result<(), String> {
    let file = folder().join("JoyDock-Setup.exe");
    let sum: String = Sha256::digest(fs::read(&file).map_err(|_| "Обновление ещё не загружено")?).iter().map(|b| format!("{b:02x}")).collect();
    if state()["sha"] != sum.as_str() { return Err("Файл обновления изменился. Проверьте обновления ещё раз".into()) }
    crate::sys::thaw();
    crate::capture::stop(true); // запись допишется до закрытия
    std::process::Command::new(&file).args(["/S", "/UPDATE"]).spawn().map_err(|e| format!("Не удалось запустить установку: {e}"))?;
    app.exit(0);
    Ok(())
}

pub fn watch(app: AppHandle) {
    std::thread::sleep(Duration::from_secs(20));
    loop {
        // во время игры сеть и диск не трогаем
        let playing = pad::runs().iter().any(|r| r.front) || crate::capture::seconds().is_some();
        if config::on("autoUpdate") && !playing { check(&app); }
        std::thread::sleep(Duration::from_secs(if playing { 600 } else { 6 * 3600 }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn picks_only_safe_updates() {
        let sha = "a".repeat(64);
        let f = |v: &str, s: &str, cur: &str| choose(&json!({ "version": v, "sha256": s }), cur);
        assert_eq!(f("0.10.0", &sha, "0.9.0").unwrap().unwrap().version, "0.10.0");
        assert!(f("0.2.0", &sha, "0.2.0").unwrap().is_none() && f("0.1.9", &sha, "0.2.0").unwrap().is_none());
        assert!(f("0.3.0", "", "0.2.0").is_err() && f("новая", &sha, "0.2.0").is_err());
    }
    #[test] fn only_https_servers() {
        assert_eq!(base("my.site/joydock/").as_deref(), Some("https://my.site/joydock"));
        assert_eq!(base("https://my.site/j/latest.json").as_deref(), Some("https://my.site/j"));
        for l in ["github.com/a/B", "https://github.com/a/B/releases", "https://github.com/a/B/releases/tag/0.8.0", "https://github.com/a/B/releases/latest/download/latest.json", "https://github.com/a/B/releases/latest/download", "https://github.com/a/B.git"] {
            assert_eq!(base(l).as_deref(), Some("https://github.com/a/B/releases/latest/download"), "{l}");
        }
        assert!(base("https://github.com/a").is_none());
        assert!(base("http://my.site").is_none() && base("").is_none() && base("https://a@b.c").is_none());
    }
}
