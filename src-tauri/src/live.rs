//! Что сейчас играет, и у каких игр Steam есть общий экран
use base64::Engine;
use serde_json::{json, Map, Value};
use std::{fs, sync::{Arc, Mutex}, time::Duration};
use tauri::{AppHandle, Emitter};
use windows::{core::Result, Media::Control::*, Storage::Streams::DataReader, Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED}};

type Session = GlobalSystemMediaTransportControlsSession;
fn mta<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    std::thread::spawn(move || unsafe { let ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok(); let r = f(); if ok { CoUninitialize() } r }).join().ok()
}

/// Относится ли плеер к программе, которую человек добавил в «Музыку»
pub fn same_app(source: &str, id: &str, name: &str) -> bool {
    let (s, i) = (source.to_lowercase(), id.to_lowercase());
    if s.is_empty() || s.contains("joydock") || s.contains("msedgewebview2") { return false }
    let file = |x: &str| x.rsplit(['\\', '/']).next().unwrap_or("").trim_end_matches(".exe").trim_end_matches(".lnk").to_string();
    let plain = |x: &str| x.chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let (fs, fi, n) = (file(&s), file(&i), plain(&name.to_lowercase()));
    s == i || fs == fi || n.chars().count() > 3 && (plain(&fs).contains(&n) || plain(&s).contains(&n))
}
fn sessions() -> Vec<(Session, bool)> {
    let apps = crate::config::get("musicApps");
    let run = || -> Result<Vec<(Session, bool)>> {
        let mut v = vec![];
        for s in GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.get()?.GetSessions()? {
            let src = s.SourceAppUserModelId()?.to_string();
            if !apps.as_array().is_some_and(|a| a.iter().any(|a| same_app(&src, a["id"].as_str().unwrap_or(""), a["name"].as_str().unwrap_or("")))) { continue }
            let on = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|x| x == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
            v.push((s, on));
        }
        v.sort_by_key(|x| !x.1);
        Ok(v)
    };
    run().unwrap_or_default()
}

/// Что играет в своём плеере или в добавленных программах. Чужие вкладки, видео и игры сюда не попадают.
pub fn media(known: String) -> Value {
    mta(move || {
        let own = crate::music::now();
        if own["playing"] == true { return own }
        match sessions().into_iter().next() { Some((s, on)) if on || own.is_null() => now(&s, on, &known).unwrap_or(own), _ => own }
    }).unwrap_or(Value::Null)
}
pub fn control(key: &str) {
    let k = key.to_string();
    mta(move || {
        let list = sessions();
        let own = crate::music::now();
        if !own.is_null() && (own["playing"] == true || !list.iter().any(|s| s.1)) { return crate::music::control(&k) }
        let Some((s, _)) = list.first() else { return };
        let r = match k.as_str() { "medianext" => s.TrySkipNextAsync(), "mediaprev" => s.TrySkipPreviousAsync(), _ => s.TryTogglePlayPauseAsync() };
        let _ = r.and_then(|a| a.get());
    });
}
/// Включить добавленную программу, если она уже открыта
pub fn play_app(id: &str) -> bool {
    let id = id.to_string();
    mta(move || {
        let apps = crate::config::get("musicApps");
        let name = apps.as_array().into_iter().flatten().find(|a| a["id"] == id.as_str()).and_then(|a| a["name"].as_str()).unwrap_or("").to_string();
        sessions().iter().any(|(s, on)| s.SourceAppUserModelId().is_ok_and(|x| same_app(&x.to_string(), &id, &name)) && (*on || { crate::music::pause(); s.TryPlayAsync().and_then(|a| a.get()).unwrap_or(false) }))
    }).unwrap_or(false)
}

fn now(s: &Session, playing: bool, known: &str) -> Result<Value> {
    let p = s.TryGetMediaPropertiesAsync()?.get()?;
    let (title, artist) = (p.Title()?.to_string(), p.Artist()?.to_string());
    if title.is_empty() { return Ok(Value::Null) }
    let key = format!("{artist}|{title}");
    let mut out = json!({ "title": title, "artist": artist, "playing": playing, "key": key });
    if key != known {
        out["cover"] = (|| -> Result<Value> {
            let st = p.Thumbnail()?.OpenReadAsync()?.get()?;
            let n = st.Size()?.min(2 << 20) as u32;
            let rd = DataReader::CreateDataReader(&st)?;
            rd.LoadAsync(n)?.get()?;
            let mut b = vec![0u8; n as usize];
            rd.ReadBytes(&mut b)?;
            Ok(format!("data:{};base64,{}", st.ContentType()?, base64::engine::general_purpose::STANDARD.encode(b)).into())
        })().unwrap_or(Value::Null);
    }
    Ok(out)
}

static BUSY: Mutex<()> = Mutex::new(());
fn file() -> std::path::PathBuf { crate::config::dir().join("players.json") }
pub fn party_known() -> Map<String, Value> { fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }

/// Категории магазина Steam: 24, 37 и 39 означают общий или разделённый экран
pub fn shared_screen(r: &Value, id: &str) -> Option<bool> {
    if r[id]["success"] != true { return None }
    Some(r[id]["data"]["categories"].as_array().into_iter().flatten().any(|c| matches!(c["id"].as_u64(), Some(24 | 37 | 39))))
}

/// Спрашивает магазин об играх, про которые ещё ничего не известно. Ответы хранятся на диске.
pub fn party_fetch(app: AppHandle, ids: Vec<String>) {
    std::thread::spawn(move || {
        let Ok(_one) = BUSY.try_lock() else { return };
        let mut known = party_known();
        let Ok(tls) = native_tls::TlsConnector::new() else { return };
        let http = ureq::AgentBuilder::new().tls_connector(Arc::new(tls)).https_only(true).timeout(Duration::from_secs(12)).build();
        for id in ids {
            if known.contains_key(&id) || id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) { continue }
            let r: Value = match http.get(&format!("https://store.steampowered.com/api/appdetails?appids={id}&filters=categories")).call() { Ok(r) => match r.into_json() { Ok(v) => v, Err(_) => continue }, Err(_) => break };
            known.insert(id.clone(), shared_screen(&r, &id).unwrap_or(false).into());
            let _ = fs::write(file(), serde_json::to_string(&known).unwrap_or_default());
            let _ = app.emit_to("main", "party", &known);
            std::thread::sleep(Duration::from_millis(1600)); // магазин ограничивает частоту запросов
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn only_added_apps_count_as_music() {
        assert!(same_app("Spotify.exe", r"{ABC}\Spotify\Spotify.exe", "Spotify") && same_app("SpotifyAB.SpotifyMusic_zpd!Spotify", "SpotifyAB.SpotifyMusic_zpd!Spotify", "Spotify"));
        assert!(same_app("ru.yandex.desktop.music", r"C:\x\YM.exe", "Yandex Music") == false && same_app("AIMP.exe", r"D:\Soft\AIMP\AIMP.exe", "AIMP"));
        assert!(!same_app("Chrome", "Spotify.exe", "Spotify") && !same_app("msedgewebview2.exe", "msedgewebview2.exe", "x") && !same_app("JoyDock.exe", "JoyDock.exe", "JoyDock") && !same_app("", "", ""));
    }
    #[test] fn reads_steam_categories() {
        let r = json!({ "10": { "success": true, "data": { "categories": [{ "id": 2 }, { "id": 39 }] } }, "20": { "success": true, "data": { "categories": [{ "id": 1 }] } }, "30": { "success": false }, "40": { "success": true, "data": [] } });
        assert_eq!((shared_screen(&r, "10"), shared_screen(&r, "20"), shared_screen(&r, "30"), shared_screen(&r, "40")), (Some(true), Some(false), None, Some(false)));
    }
}
