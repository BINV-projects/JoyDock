//! Погода Open-Meteo: без ключа и без регистрации. На сервер уходят только координаты выбранного города.
use crate::config;
use serde_json::{json, Map, Value};
use std::{sync::{Arc, Mutex}, time::{Duration, Instant}};

static LAST: Mutex<Option<(Instant, String, Value)>> = Mutex::new(None);

pub fn encode(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn get(url: &str) -> Result<Value, String> {
    let tls = native_tls::TlsConnector::new().map_err(|e| e.to_string())?;
    ureq::AgentBuilder::new().tls_connector(Arc::new(tls)).https_only(true).timeout(Duration::from_secs(12)).user_agent(concat!("JoyDock/", env!("CARGO_PKG_VERSION"))).build()
        .get(url).call().map_err(|_| "Нет связи с сервисом погоды".to_string())?.into_json().map_err(|_| "Сервис погоды ответил непонятно".into())
}

pub fn cities(name: &str, country: &str) -> Result<Vec<Value>, String> {
    if name.trim().chars().count() < 2 { return Ok(vec![]) }
    let c = if country.len() == 2 && country.chars().all(|c| c.is_ascii_alphabetic()) { format!("&countryCode={}", country.to_uppercase()) } else { String::new() };
    let r = get(&format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=20&language={}&format=json{c}", encode(name.trim()), match crate::i18n::lang() { "kk" => "ru", "uz" => "en", l => l }))?;
    Ok(r["results"].as_array().into_iter().flatten().filter(|x| x["feature_code"].as_str().is_none_or(|f| f.starts_with("PPL")))
        .map(|x| json!({ "name": x["name"], "region": x["admin1"], "country": x["country"], "code": x["country_code"], "lat": x["latitude"], "lon": x["longitude"] })).collect())
}

/// Обновляется раз в полчаса; при обрыве связи остаётся прошлый ответ
pub fn now() -> Result<Value, String> {
    let c = config::get("city");
    let (Some(lat), Some(lon)) = (c["lat"].as_f64(), c["lon"].as_f64()) else { return Ok(Value::Null) };
    let key = format!("{lat},{lon}");
    let old = LAST.lock().ok().and_then(|l| l.clone()).filter(|l| l.1 == key);
    if let Some((t, _, v)) = &old { if t.elapsed() < Duration::from_secs(1800) { return Ok(v.clone()) } }
    let r = get(&format!("https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,apparent_temperature,relative_humidity_2m,is_day,weather_code,wind_speed_10m&hourly=temperature_2m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=6&wind_speed_unit=ms"));
    match r {
        Ok(v) if v["current"]["temperature_2m"].is_number() => {
            let mut p = Map::new(); p.insert("tzOffset".into(), v["utc_offset_seconds"].clone()); config::patch(&p);
            if let Ok(mut l) = LAST.lock() { *l = Some((Instant::now(), key, v.clone())) }
            Ok(v)
        }
        Ok(_) => Err("Сервис погоды не знает этот город".into()),
        Err(e) => old.map(|o| o.2).ok_or(e),
    }
}
