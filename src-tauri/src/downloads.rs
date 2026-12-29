//! Ход загрузок Steam в реальном времени.
//! Файл игры (appmanifest) Steam переписывает редко, поэтому он только опора. Живые данные: журнал logs/content_log.txt
//! (начало, этап, скорость раз в минуту), а между его строками считаем байты, которые принимает сетевая карта.
use crate::{games::{steam_art, steam_libs, steam_root, val, vdf}, sys::read};
use serde_json::{json, Value};
use std::{collections::{HashMap, VecDeque}, fs, io::{Read, Seek, SeekFrom}, sync::Mutex, time::Instant};
use windows::Win32::{Foundation::CloseHandle, NetworkManagement::IpHelper::*, System::{SystemInformation::GetLocalTime, Threading::*}};
use winreg::{enums::*, RegKey};

#[derive(Default, Debug, Clone)]
struct App { base: u64, total: u64, sum: f64, running: bool, paused: bool, phase: &'static str, began: i64 }
#[derive(Default)]
struct Log { apps: HashMap<String, App>, last: i64, rate: f64, rates: u32, pos: u64 }

fn secs(y: i64, m: i64, d: i64, h: i64, n: i64, s: i64) -> i64 {
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    (365 * y + y / 4 - y / 100 + y / 400 + (m * 306 + 5) / 10 + d) * 86400 + h * 3600 + n * 60 + s
}
fn stamp(l: &str) -> Option<(i64, &str)> {
    let (t, rest) = l.strip_prefix('[')?.split_once("] ")?;
    let v: Vec<i64> = t.split(|c: char| !c.is_ascii_digit()).map(|x| x.parse().ok()).collect::<Option<_>>()?;
    if v.len() == 6 { Some((secs(v[0], v[1], v[2], v[3], v[4], v[5]), rest)) } else { None }
}

impl Log {
    fn line(&mut self, l: &str) {
        let Some((at, s)) = stamp(l.trim_end()) else { return };
        if let Some(r) = s.strip_prefix("Current download rate: ") {
            // скорость в строке — средняя с прошлой такой строки
            let Some(mbit) = r.split(' ').next().and_then(|x| x.parse::<f64>().ok()) else { return };
            self.rate = mbit * 125_000.0;
            for a in self.apps.values_mut().filter(|a| a.running) { a.sum += self.rate * (at - self.last.max(a.began)).clamp(0, 120) as f64 }
            self.last = at; self.rates += 1;
            return;
        }
        let Some((id, what)) = s.strip_prefix("AppID ").and_then(|x| x.split_once(' ')) else { return };
        if !id.bytes().all(|c| c.is_ascii_digit()) { return }
        let a = self.apps.entry(id.into()).or_default();
        if let Some(x) = what.strip_prefix("update started : download ") {
            let mut n = x.split(',').next().unwrap_or("").split('/').map(|v| v.trim().parse::<u64>().unwrap_or(0));
            let (b, t) = (n.next().unwrap_or(0), n.next().unwrap_or(0));
            // кэш шейдеров той же игры качается отдельно и к самой загрузке не относится
            if t > 0 && !(a.running && t < a.total / 20) { *a = App { base: b, total: t, running: true, phase: "down", began: at, ..Default::default() } }
        } else if what.contains("update canceled") || what.starts_with("scheduler finish") || what.starts_with("finished update") { a.running = false }
        else if let Some((_, st)) = what.split_once("state changed : ") {
            a.paused = st.contains("Update Paused");
            a.running = st.contains("Update Running") && !a.paused;
            if st.trim_end_matches(',') == "Fully Installed" { *a = App::default() }
        } else if let Some((_, st)) = what.split_once("update changed : ") {
            a.phase = if st.contains("Committing") { "install" } else if st.contains("Downloading") || st.contains("Staging") { "down" } else if st.contains("Preallocating") { "prep" } else if st.contains("Validating") || st.contains("Verifying") { "check" } else { a.phase };
        }
    }
    /// Дочитать новые строки. true — журнал есть
    fn read(&mut self, p: &std::path::Path) -> bool {
        let Ok(mut f) = fs::File::open(p) else { return false };
        let len = f.metadata().map(|m| m.len()).unwrap_or(0);
        if len < self.pos { *self = Log::default() }
        if len == self.pos { return true }
        let from = self.pos.max(len.saturating_sub(8 << 20));
        let mut b = vec![];
        if f.seek(SeekFrom::Start(from)).is_err() || f.take(8 << 20).read_to_end(&mut b).is_err() { return true }
        let end = b.iter().rposition(|c| *c == b'\n').map(|i| i + 1).unwrap_or(0);
        for l in String::from_utf8_lossy(&b[..end]).lines() { self.line(l) }
        self.pos = from + end as u64;
        true
    }
}

/// Сколько байт приняли сетевые карты с включения компьютера
fn received() -> u64 {
    unsafe {
        let mut t = std::ptr::null_mut();
        if GetIfTable2(&mut t).is_err() || t.is_null() { return 0 }
        let rows = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
        let (mut hw, mut any) = (0u64, 0u64);
        for r in rows {
            let f = r.InterfaceAndOperStatusFlags._bitfield;
            if f & 2 != 0 || r.Type == 24 { continue } // фильтр поверх карты или сам компьютер
            if f & 1 != 0 { hw += r.InOctets } else { any = any.max(r.InOctets) }
        }
        FreeMibTable(t as *const _);
        if hw > 0 { hw } else { any }
    }
}
fn now() -> i64 { let t = unsafe { GetLocalTime() }; secs(t.wYear as i64, t.wMonth as i64, t.wDay as i64, t.wHour as i64, t.wMinute as i64, t.wSecond as i64) }
fn steam_on() -> bool {
    let pid: u32 = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam\ActiveProcess").and_then(|k| k.get_value("pid")).unwrap_or(0);
    if pid == 0 { return false }
    unsafe { let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false }; let mut c = 0; let ok = GetExitCodeProcess(h, &mut c).is_ok() && c == 259; let _ = CloseHandle(h); ok }
}

/// Счёт между строками журнала
#[derive(Default)]
struct Meter { net: u64, k: f64, pend: f64, since: f64, from: f64, seen: u32, ring: VecDeque<(f64, u64)>, best: HashMap<String, (u64, u64, u64)>, manifest: HashMap<String, u64> }
impl Meter {
    /// t — секунды, net — счётчик карты
    fn tick(&mut self, t: f64, net: u64, log: &Log, idle: i64) {
        if self.ring.is_empty() { self.k = 0.96; self.net = net; self.from = t; self.seen = log.rates; self.pend = if log.rates > 0 { log.rate * idle.clamp(0, 75) as f64 } else { 0.0 } }
        let d = net.saturating_sub(self.net) as f64; self.net = net; self.since += d;
        if log.rates != self.seen {
            // журнал сказал точную скорость: заодно узнаём, какая доля трафика принадлежит Steam
            let span = t - self.from; self.from = t; if log.rates == self.seen + 1 && self.since > 1e6 && span > 20.0 { self.k = (log.rate * span / self.since).clamp(0.2, 1.0) }
            self.seen = log.rates; self.pend = 0.0; self.since = 0.0;
        } else { self.pend += d * self.k }
        self.ring.push_back((t, net)); while self.ring.front().is_some_and(|x| t - x.0 > 30.0) && self.ring.len() > 2 { self.ring.pop_front(); }
    }
    fn speed(&self, secs: f64) -> f64 {
        let Some(l) = self.ring.back() else { return 0.0 };
        let Some(f) = self.ring.iter().rev().find(|x| l.0 - x.0 >= secs).or(self.ring.front()) else { return 0.0 };
        if l.0 - f.0 < 0.5 { 0.0 } else { l.1.saturating_sub(f.1) as f64 / (l.0 - f.0) * self.k }
    }
    /// Скачано на эту секунду. Назад полоска не идёт, до конца сама не доходит
    fn done(&mut self, id: &str, a: &App, manifest: u64, total: u64, live: bool) -> u64 {
        if self.manifest.insert(id.into(), manifest).is_some_and(|o| o != manifest) && a.total == 0 { self.pend = 0.0 }
        let same = a.total > 0 && a.total >= total / 2;
        let e = (if same { a.base as f64 + a.sum } else { manifest as f64 } + if live { self.pend } else { 0.0 }) as u64;
        let e = e.max(manifest).min(if live { total - total / 200 } else { total });
        let b = self.best.entry(id.into()).or_insert((total, a.base, 0));
        if b.0 != total || b.1 > a.base + total / 50 { *b = (total, a.base, 0) }
        b.2 = b.2.max(e); b.2
    }
}

struct State { log: Log, meter: Meter, start: Instant }
static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Загрузки Steam. Epic и GOG ход загрузки другим программам не сообщают.
pub fn list() -> Vec<Value> {
    let Some(root) = steam_root() else { return vec![] };
    let on = steam_on();
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let st = g.get_or_insert_with(|| State { log: Log::default(), meter: Meter::default(), start: Instant::now() });
    let journal = st.log.read(&root.join("logs").join("content_log.txt"));
    st.meter.tick(st.start.elapsed().as_secs_f64(), received(), &st.log, now() - st.log.last);
    let mut out = vec![];
    for lib in steam_libs() {
        for f in fs::read_dir(lib.join("steamapps")).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().into_owned();
            if !n.starts_with("appmanifest_") || !n.ends_with(".acf") { continue }
            let Some(v) = read(f.path()).map(|t| vdf(&t)) else { continue };
            let num = |k| val(&v, k).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
            let (Some(id), Some(name)) = (val(&v, "appid"), val(&v, "name")) else { continue };
            let (all, done, flags) = (num("BytesToDownload"), num("BytesDownloaded"), num("StateFlags"));
            let a = st.log.apps.get(id).cloned().unwrap_or_default();
            let live = on && if journal && a.total > 0 { a.running } else { flags & 256 != 0 && flags & 512 == 0 };
            let total = if all > 0 { all } else if live { a.total } else { 0 };
            if total == 0 || (done >= total && !live) { continue }
            let phase = if live && !a.phase.is_empty() { a.phase } else { "down" };
            let got = st.meter.done(id, &a, done, total, live && phase == "down");
            let (fast, avg) = if live && phase == "down" { (st.meter.speed(3.0), st.meter.speed(20.0)) } else { (0.0, 0.0) };
            out.push(json!({ "id": id, "name": name, "done": got, "total": total, "active": live, "paused": !live && (a.paused || flags & 512 != 0), "phase": phase,
                "speed": fast as u64, "eta": if avg > 30_000.0 { Some(((total - got) as f64 / avg) as u64) } else { None }, "art": steam_art(&root, id) }));
        }
    }
    out.sort_by_key(|d| d["active"] != true);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn log(s: &str) -> Log { let mut l = Log::default(); for x in s.lines() { l.line(x.trim()) } l }
    const RUN: &str = "[2026-12-28 14:48:23] AppID 427520 App update changed : Running Update,Preallocating,
        [2026-12-28 14:48:26] AppID 427520 update started : download 19847568/1290537248, store 0/0, reuse 0/0, delta 0/0, stage 0/2000000000
        [2026-12-28 14:48:26] AppID 427520 App state changed : Update Required,Update Queued,Update Running,Update Started,
        [2026-12-28 14:48:26] AppID 427520 App update changed : Running Update,Downloading,Staging,
        [2026-12-28 14:49:35] Current download rate: 108.111 Mbps";
    #[test] fn journal() {
        let l = log(RUN); let a = &l.apps["427520"];
        assert!(a.running && a.phase == "down"); assert_eq!((a.base, a.total), (19847568, 1290537248));
        assert!((a.sum - 108.111 * 125_000.0 * 69.0).abs() < 1.0);
        assert_eq!(log(&format!("{RUN}\n[2026-12-28 14:49:40] AppID 427520 update started : download 0/5000, store 0/0")).apps["427520"].total, 1290537248);
        assert_eq!(log(&format!("{RUN}\n[2026-12-28 14:49:57] AppID 427520 App update changed : Running Update,Committing,")).apps["427520"].phase, "install");
        let p = log(&format!("{RUN}\n[2026-12-28 14:50:00] AppID 427520 state changed : Update Required,Update Paused,Update Started,"));
        assert!(p.apps["427520"].paused && !p.apps["427520"].running);
        assert_eq!(log(&format!("{RUN}\n[2026-12-28 14:50:04] AppID 427520 state changed : Fully Installed,")).apps["427520"].total, 0);
        assert_eq!(secs(2027, 1, 1, 0, 0, 1) - secs(2026, 12, 31, 23, 59, 59), 2); assert_eq!(secs(2028, 3, 1, 0, 0, 0) - secs(2028, 2, 28, 0, 0, 0), 2 * 86400);
    }
    /// Десять минут загрузки 10 МБ/с, рядом идёт ещё 5 МБ/с чужого трафика: счёт должен остаться верным
    #[test] fn moves_every_second() {
        let total = 6_000_000_000u64; let mut l = log(&format!("[2026-12-28 10:00:00] AppID 7 update started : download 0/{total}, store 0/0\n[2026-12-28 10:00:00] AppID 7 state changed : Update Running,"));
        let (mut m, mut prev, mut worst) = (Meter::default(), 0, 0f64);
        for t in 0..=590u64 {
            if t > 0 && t % 60 == 0 { l.line(&format!("[2026-12-28 10:{:02}:00] Current download rate: 80.000 Mbps", t / 60)) }
            m.tick(t as f64, 1_000_000_000 + t * 15_000_000, &l, 0);
            let a = l.apps["7"].clone(); let d = m.done("7", &a, 0, total, true);
            assert!(d >= prev); if t > 130 { worst = worst.max((d as f64 - t as f64 * 1e7).abs() / total as f64) } prev = d;
        }
        assert!(worst < 0.01, "ошибка {worst}"); assert!((m.speed(3.0) - 1e7).abs() < 5e5, "{}", m.speed(3.0));
        assert!(m.done("7", &App { base: 0, total, sum: 9e9, ..Default::default() }, 0, total, true) < total);
    }
    #[test] fn network_counter() { println!("принято байт: {}", received()); }
}
