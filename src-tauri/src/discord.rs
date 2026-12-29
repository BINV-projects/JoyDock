//! Discord: статус «играет в JoyDock» и список тех, кто сидит в звонке.
//! Всё идёт через программу Discord на этом компьютере (её официальный RPC). Нужен номер приложения с discord.com/developers.
//! Секретного ключа нет: вход подтверждает сам человек в окне Discord (PKCE). Сообщений и звука JoyDock не видит.
use crate::{ai::crypt, config, pad, sys};
use base64::Engine;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, fs::{self, File}, io::{Read, Write}, os::windows::io::AsRawHandle, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex}, thread::sleep, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use windows::Win32::{Foundation::HANDLE, Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG}, System::Pipes::PeekNamedPipe};

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Person { pub id: String, pub name: String, pub mute: bool, pub deaf: bool, pub talk: bool }
#[derive(Clone, Default)]
struct State { link: &'static str, voice: &'static str, user: String, call: Option<(String, Vec<Person>)> }
static STATE: Mutex<Option<State>> = Mutex::new(None);
static LOGIN: AtomicBool = AtomicBool::new(false);
static LOGOUT: AtomicBool = AtomicBool::new(false);

fn set(f: impl FnOnce(&mut State)) { if let Ok(mut s) = STATE.lock() { f(s.get_or_insert_with(State::default)) } }
fn snap() -> State { STATE.lock().ok().and_then(|s| s.clone()).unwrap_or_default() }
pub fn ok_id(s: &str) -> bool { (17..=20).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit()) }
/// Номер приложения: из настроек, вшитый при сборке или из latest.json на сервере обновлений
pub fn id() -> String { [config::get("discordId").as_str().unwrap_or("").to_string(), include_str!("discord.txt").trim().to_string(), config::get("discordAuto").as_str().unwrap_or("").to_string()].into_iter().find(|s| ok_id(s)).unwrap_or_default() }

pub fn state() -> Value {
    let s = snap();
    json!({ "id": id(), "link": s.link, "voice": s.voice, "user": s.user, "call": s.call.map(|c| json!({ "name": c.0, "people": c.1.iter().map(|p| json!({ "name": p.name, "mute": p.mute, "deaf": p.deaf, "talk": p.talk })).collect::<Vec<_>>() })) })
}
pub fn call() -> Option<Vec<Person>> { if config::on("voice") { snap().call.map(|c| c.1).filter(|p| !p.is_empty()) } else { None } }
pub fn login() { LOGIN.store(true, Relaxed) }
pub fn logout() { let _ = fs::remove_file(file()); LOGOUT.store(true, Relaxed) }

// ---------- вход ----------
fn file() -> std::path::PathBuf { config::dir().join("discord.key") }
fn secs() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
fn b64(b: &[u8]) -> String { base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b) }
fn verifier() -> String { let mut b = [0u8; 48]; unsafe { let _ = BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG); } b64(&b) }
fn challenge(v: &str) -> String { b64(&Sha256::digest(v.as_bytes())) }
fn tokens() -> Option<Value> { serde_json::from_slice(&crypt(&fs::read(file()).ok()?, false)?).ok() }
fn ask_token(id: &str, form: &[(&str, &str)]) -> Option<String> {
    let http = ureq::AgentBuilder::new().tls_connector(Arc::new(native_tls::TlsConnector::new().ok()?)).https_only(true).timeout(Duration::from_secs(20)).build();
    let mut f = vec![("client_id", id)]; f.extend_from_slice(form);
    let v: Value = http.post("https://discord.com/api/oauth2/token").send_form(&f).ok()?.into_json().ok()?;
    let a = v["access_token"].as_str()?.to_string();
    let t = json!({ "id": id, "access": a, "refresh": v["refresh_token"], "till": secs() + v["expires_in"].as_u64().unwrap_or(600_000) });
    let _ = fs::write(file(), crypt(t.to_string().as_bytes(), true)?);
    Some(a)
}
/// Сохранённый вход; старый продлевается сам
fn access(id: &str) -> Option<String> {
    let t = tokens().filter(|t| t["id"] == id)?;
    if t["till"].as_u64().unwrap_or(0) > secs() + 3600 { return t["access"].as_str().map(String::from) }
    ask_token(id, &[("grant_type", "refresh_token"), ("refresh_token", t["refresh"].as_str()?)])
}

// ---------- канал к программе Discord ----------
struct Pipe { f: File, buf: Vec<u8> }
fn frame(op: u32, v: &Value) -> Vec<u8> { let b = v.to_string().into_bytes(); [&op.to_le_bytes()[..], &(b.len() as u32).to_le_bytes()[..], &b].concat() }
fn unframe(buf: &mut Vec<u8>) -> Option<(u32, Value)> {
    if buf.len() < 8 { return None }
    let (op, n) = (u32::from_le_bytes(buf[..4].try_into().ok()?), u32::from_le_bytes(buf[4..8].try_into().ok()?) as usize);
    if n > 4 << 20 { buf.clear(); return Some((2, Value::Null)) }
    if buf.len() < 8 + n { return None }
    let v = serde_json::from_slice(&buf[8..8 + n]).unwrap_or(Value::Null);
    buf.drain(..8 + n);
    Some((op, v))
}
impl Pipe {
    fn open(base: &str) -> Option<Pipe> { (0..10).find_map(|n| fs::OpenOptions::new().read(true).write(true).open(format!("{base}{n}")).ok()).map(|f| Pipe { f, buf: vec![] }) }
    fn send(&mut self, op: u32, v: &Value) -> Option<()> { self.f.write_all(&frame(op, v)).ok() }
    fn cmd(&mut self, cmd: &str, nonce: &str, args: Value) -> Option<()> { self.send(1, &json!({ "cmd": cmd, "nonce": nonce, "args": args })) }
    fn sub(&mut self, on: bool, evt: &str, ch: &str) -> Option<()> { self.send(1, &json!({ "cmd": if on { "SUBSCRIBE" } else { "UNSUBSCRIBE" }, "evt": evt, "nonce": "sub", "args": { "channel_id": ch } })) }
    /// Чтение не ждёт: иначе запись в тот же канал встала бы в очередь за ним. None — Discord закрылся
    fn poll(&mut self) -> Option<Vec<Value>> {
        loop {
            let mut n = 0u32;
            unsafe { PeekNamedPipe(HANDLE(self.f.as_raw_handle()), None, 0, None, Some(&mut n), None).ok()? }
            if n == 0 { break }
            let mut b = vec![0; n.min(65536) as usize];
            let k = self.f.read(&mut b).ok()?;
            self.buf.extend_from_slice(&b[..k]);
        }
        let mut out = vec![];
        while let Some((op, v)) = unframe(&mut self.buf) { match op { 1 => out.push(v), 2 => return None, 3 => self.send(4, &v)?, _ => {} } }
        Some(out)
    }
}

// ---------- статус ----------
fn activity(game: Option<(String, u64)>, since: u64) -> Value {
    let (text, at) = match game { Some((n, m)) => (crate::i18n::tr(&format!("Играет: {n}")), secs() / 60 * 60 - m * 60), None => (crate::i18n::tr("Выбирает, во что поиграть"), since) };
    let text: String = text.chars().take(120).collect();
    json!({ "type": 0, "details": text, "state": crate::i18n::tr("С геймпада на диване"), "timestamps": { "start": at }, "buttons": [{ "label": crate::i18n::tr("Скачать JoyDock").chars().take(31).collect::<String>(), "url": "https://github.com/BINV-projects/JoyDock/releases/latest" }], "instance": false })
}
fn people(c: &Value, talk: &HashSet<String>) -> Vec<Person> {
    c["voice_states"].as_array().into_iter().flatten().map(|p| {
        let (u, s) = (&p["user"], &p["voice_state"]);
        let id = u["id"].as_str().unwrap_or("").to_string();
        let name = [&p["nick"], &u["global_name"], &u["username"]].into_iter().filter_map(|x| x.as_str()).find(|x| !x.trim().is_empty()).unwrap_or("?").chars().take(24).collect();
        let on = |k: &str| s[k] == true;
        Person { talk: talk.contains(&id), id, name, mute: on("mute") || on("self_mute") || on("suppress"), deaf: on("deaf") || on("self_deaf") }
    }).collect()
}

/// Один сеанс связи. Возвращает, сколько подождать перед следующим
fn session(base: &str, id: &str, stop: &dyn Fn() -> bool) -> Duration {
    let again = Duration::from_secs(8);
    let Some(mut p) = Pipe::open(base) else { LOGIN.store(false, Relaxed); set(|s| *s = State { link: "off", ..Default::default() }); return again };
    if p.send(0, &json!({ "v": 1, "client_id": id })).is_none() { return again }
    let since = secs();
    let t0 = Instant::now();
    let (mut ready, mut authed, mut tried) = (false, false, false);
    let (mut shown, mut shown_at, mut looked, mut asked) = (String::new(), None::<Instant>, None::<Instant>, None::<Instant>);
    let (mut verify, mut chan, mut talk) = (String::new(), String::new(), HashSet::new());
    let r = (|| -> Option<()> {
        loop {
            if stop() { return None }
            for m in p.poll()? {
                let (cmd, evt, nonce, d) = (m["cmd"].as_str().unwrap_or(""), m["evt"].as_str().unwrap_or(""), m["nonce"].as_str().unwrap_or(""), &m["data"]);
                match (cmd, evt) {
                    ("DISPATCH", "READY") => { ready = true; set(|s| *s = State { link: "on", voice: "need", ..Default::default() }) }
                    ("DISPATCH", "SPEAKING_START" | "SPEAKING_STOP") => {
                        let u = d["user_id"].as_str().unwrap_or("").to_string(); let on = evt == "SPEAKING_START";
                        set(|s| if let Some(x) = s.call.as_mut().and_then(|c| c.1.iter_mut().find(|x| x.id == u)) { x.talk = on });
                        if on { talk.insert(u); } else { talk.remove(&u); }
                    }
                    ("AUTHORIZE", "ERROR") => { asked = None; set(|s| s.voice = "denied") }
                    ("AUTHORIZE", _) if nonce == "login" => {
                        asked = None;
                        let code = d["code"].as_str().unwrap_or("");
                        match ask_token(id, &[("grant_type", "authorization_code"), ("code", code), ("code_verifier", &verify)]) { Some(t) => p.cmd("AUTHENTICATE", "auth", json!({ "access_token": t }))?, None => set(|s| s.voice = "nokey") }
                    }
                    ("AUTHENTICATE", "ERROR") => { let _ = fs::remove_file(file()); set(|s| s.voice = "need") }
                    ("AUTHENTICATE", _) => { authed = true; let n = d["user"]["global_name"].as_str().or(d["user"]["username"].as_str()).unwrap_or("").to_string(); set(|s| { s.voice = "on"; s.user = n }) }
                    ("GET_SELECTED_VOICE_CHANNEL", "ERROR") => set(|s| { s.voice = "denied"; s.call = None }),
                    ("GET_SELECTED_VOICE_CHANNEL", _) => {
                        let c = d["id"].as_str().unwrap_or("").to_string();
                        if c != chan {
                            for (on, ch) in [(false, &chan), (true, &c)] { if !ch.is_empty() { for e in ["SPEAKING_START", "SPEAKING_STOP"] { p.sub(on, e, ch)? } } }
                            chan = c.clone(); talk.clear();
                        }
                        let l = people(d, &talk);
                        set(|s| s.call = if c.is_empty() { None } else { Some((d["name"].as_str().unwrap_or("").into(), l)) });
                    }
                    _ => {}
                }
            }
            if !ready { if t0.elapsed() > Duration::from_secs(10) { return None } sleep(Duration::from_millis(100)); continue }
            // статус меняем не чаще раза в 5 секунд: так просит Discord
            if shown_at.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
                let game = pad::runs().into_iter().filter(|r| r.seen).max_by_key(|r| r.front).filter(|_| config::on("discordGame")).map(|r| (r.name, r.at.elapsed().as_secs() / 60));
                let key = if config::on("discordRpc") { format!("+{}", game.as_ref().map(|g| g.0.as_str()).unwrap_or("")) } else { "-".into() };
                if key != shown { let a = if key == "-" { Value::Null } else { activity(game, since) }; p.cmd("SET_ACTIVITY", "act", json!({ "pid": std::process::id(), "activity": a }))?; shown = key; shown_at = Some(Instant::now()); }
            }
            if LOGOUT.swap(false, Relaxed) { return None }
            if config::on("voice") {
                if !authed && !tried { tried = true; if let Some(t) = access(id) { p.cmd("AUTHENTICATE", "auth", json!({ "access_token": t }))? } }
                if LOGIN.swap(false, Relaxed) && !authed {
                    verify = verifier(); asked = Some(Instant::now()); set(|s| s.voice = "ask");
                    p.cmd("AUTHORIZE", "login", json!({ "client_id": id, "scopes": ["identify", "rpc.voice.read"], "code_challenge": challenge(&verify), "code_challenge_method": "S256" }))?;
                }
                if asked.is_some_and(|t| t.elapsed() > Duration::from_secs(120)) { asked = None; set(|s| s.voice = "need") }
                if authed && looked.is_none_or(|t| t.elapsed() > Duration::from_millis(1500)) { looked = Some(Instant::now()); p.cmd("GET_SELECTED_VOICE_CHANNEL", "chan", json!({}))? }
            } else if authed && snap().call.is_some() { set(|s| s.call = None) }
            sleep(Duration::from_millis(80));
        }
    })();
    let _ = r;
    LOGIN.store(false, Relaxed);
    set(|s| *s = State { link: if ready { "off" } else { "badid" }, ..Default::default() });
    if ready { Duration::from_secs(3) } else { Duration::from_secs(20) }
}

pub fn run() {
    loop {
        let me = id();
        let want = || config::on("discordRpc") || config::on("voice");
        if me.is_empty() || !want() { set(|s| *s = State::default()); sleep(Duration::from_secs(1)); continue }
        let wait = session(r"\\.\pipe\discord-ipc-", &me, &|| id() != me || !want());
        let t = Instant::now(); while t.elapsed() < wait && id() == me && !LOGIN.load(Relaxed) { sleep(Duration::from_millis(300)) }
    }
}
/// Номер приложения из буфера обмена
pub fn paste() -> Result<(), String> {
    let s = sys::clipboard().unwrap_or_default().trim().to_string();
    if !ok_id(&s) { return Err("В буфере обмена нет Application ID. Это число из 17–20 цифр".into()) }
    if let Value::Object(p) = json!({ "discordId": s }) { config::patch(&p) }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::{core::PCWSTR, Win32::{Foundation::CloseHandle, Storage::FileSystem::{ReadFile, WriteFile, PIPE_ACCESS_DUPLEX}, System::Pipes::*}};
    #[test] fn frames() {
        let mut b = [frame(1, &json!({ "a": 1 })), frame(3, &json!("п"))].concat(); let tail = b.split_off(b.len() - 2);
        assert_eq!(unframe(&mut b), Some((1, json!({ "a": 1 })))); assert_eq!(unframe(&mut b), None); b.extend(tail); assert_eq!(unframe(&mut b), Some((3, json!("п"))));
        // пример из RFC 7636
        assert_eq!(challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert!(verifier().len() == 64 && verifier() != verifier()); assert!(ok_id("207646673902501888") && !ok_id("20764667390250188x") && !ok_id("123"));
    }
    /// Поддельный Discord: рукопожатие, статус, вход по сохранённому токену, двое в звонке, один говорит, потом выход
    #[test] fn whole_talk() {
        let me = "123456789012345678";
        if let Value::Object(p) = json!({ "voice": true, "discordRpc": true, "discordGame": true }) { config::patch(&p) }
        fs::write(file(), crypt(json!({ "id": me, "access": "T", "refresh": "R", "till": secs() + 99999 }).to_string().as_bytes(), true).unwrap()).unwrap();
        let h = unsafe { CreateNamedPipeW(PCWSTR(sys::wide(r"\\.\pipe\jdtest-0").as_ptr()), PIPE_ACCESS_DUPLEX, PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT, 1, 65536, 65536, 0, None) }; assert!(!h.is_invalid());
        let h = h.0 as isize;
        let srv = std::thread::spawn(move || unsafe {
            let h = HANDLE(h as *mut _); let _ = ConnectNamedPipe(h, None);
            let (mut buf, mut got, mut asks) = (vec![], vec![], 0);
            let send = |v: Value| { let mut n = 0; let _ = WriteFile(h, Some(&frame(1, &v)), Some(&mut n), None); };
            loop {
                let mut b = [0u8; 4096]; let mut n = 0; if ReadFile(h, Some(&mut b), Some(&mut n), None).is_err() || n == 0 { break }
                buf.extend_from_slice(&b[..n as usize]);
                while let Some((op, v)) = unframe(&mut buf) {
                    if op == 0 { got.push(format!("hello {}", v["client_id"].as_str().unwrap())); send(json!({ "cmd": "DISPATCH", "evt": "READY", "data": {} })); continue }
                    let c = v["cmd"].as_str().unwrap().to_string();
                    match c.as_str() {
                        "AUTHENTICATE" => send(json!({ "cmd": c, "nonce": v["nonce"], "data": { "user": { "username": "big" } } })),
                        "GET_SELECTED_VOICE_CHANNEL" => { asks += 1; send(json!({ "cmd": c, "nonce": v["nonce"], "data": if asks > 2 { Value::Null } else { json!({ "id": "5", "name": "Общий", "voice_states": [{ "nick": "Аня", "user": { "id": "1", "username": "a" }, "voice_state": { "self_mute": true } }, { "nick": null, "user": { "id": "2", "username": "bob", "global_name": "Боб" }, "voice_state": {} }] }) } })) }
                        "SUBSCRIBE" if v["evt"] == "SPEAKING_STOP" => send(json!({ "cmd": "DISPATCH", "evt": "SPEAKING_START", "data": { "user_id": "2" } })),
                        _ => {}
                    }
                    if c != "GET_SELECTED_VOICE_CHANNEL" { got.push(format!("{c} {} {}", v["evt"].as_str().unwrap_or(""), v["args"]["activity"]["state"].as_str().unwrap_or(""))) }
                }
            }
            let _ = CloseHandle(h); got
        });
        let (t, seen) = (Instant::now(), Mutex::new((false, false)));
        session(r"\\.\pipe\jdtest-", me, &|| {
            let c = call(); let mut s = seen.lock().unwrap();
            if let Some(l) = &c { if l.len() == 2 && l[0].mute && !l[0].talk && l[1].name == "Боб" && l[1].talk { s.0 = true } } else if s.0 { s.1 = true }
            s.1 || t.elapsed() > Duration::from_secs(12)
        });
        let got = srv.join().unwrap(); println!("{got:#?}"); assert_eq!(*seen.lock().unwrap(), (true, true));
        assert!(got[0].contains(me) && got.iter().any(|g| g.starts_with("SET_ACTIVITY")) && got.iter().filter(|g| g.contains("UNSUBSCRIBE")).count() == 2);
        let _ = fs::remove_file(file());
    }
}
