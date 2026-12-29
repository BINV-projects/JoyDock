//! Поток геймпада: читает все контроллеры через SDL3 и решает, кому сейчас идут нажатия
use crate::{config, input, play::{self, Stick}, snap, sys};
use sdl3_sys::everything::*;
use serde_json::{json, Value};
use std::{collections::HashMap, ffi::{CStr, CString}, sync::{atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering::Relaxed}, mpsc, Mutex, OnceLock}, thread::sleep, time::{Duration, Instant}};
use tauri::{AppHandle, Emitter};

pub enum Cmd { Rumble { low: f32, high: f32, ms: u32 }, Calibrate, Mapping(String) }
pub static TX: OnceLock<mpsc::Sender<Cmd>> = OnceLock::new();
pub static MAIN: AtomicIsize = AtomicIsize::new(0);      // окно JoyDock
pub static OVERLAY: AtomicIsize = AtomicIsize::new(0);   // оверлей поверх игры
pub static UNDER: AtomicIsize = AtomicIsize::new(0);     // окно, поверх которого он открыт
/// Окно, о котором сейчас речь: игра под оверлеем или то, что на экране
pub fn subject() -> isize { let u = UNDER.load(Relaxed); if u != 0 && OVERLAY.load(Relaxed) != 0 { u } else { sys::fg() } }
pub static WEB: AtomicBool = AtomicBool::new(false);      // в оверлее открыт сайт
pub static PRESSED: AtomicBool = AtomicBool::new(false);  // на геймпаде что-то нажато
pub static KEYBOARD: AtomicBool = AtomicBool::new(false); // открыта экранная клавиатура
pub static TEST: AtomicBool = AtomicBool::new(false);     // открыт экран проверки
pub static LAST_USE: AtomicU64 = AtomicU64::new(0);       // последнее нажатие, мс от старта
/// Игры, запущенные сейчас, в том числе свёрнутые
#[derive(Clone)]
pub struct Run { pub id: String, pub name: String, pub dir: std::path::PathBuf, pub seen: bool, pub front: bool, pub at: Instant, pub secs: u64 }
pub static RUNS: Mutex<Vec<Run>> = Mutex::new(Vec::new());
pub fn runs() -> Vec<Run> { RUNS.lock().map(|r| r.clone()).unwrap_or_default() }
static PADS: Mutex<Vec<Value>> = Mutex::new(Vec::new());

pub fn send(c: Cmd) { if let Some(t) = TX.get() { let _ = t.send(c); } }
pub fn pads() -> Vec<Value> { PADS.lock().map(|p| p.clone()).unwrap_or_default() }
pub fn clock() -> u64 { static T: OnceLock<Instant> = OnceLock::new(); T.get_or_init(Instant::now).elapsed().as_millis() as u64 }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode { Ui, Overlay, Web, Keyboard, Desktop, Game, Off }
impl Mode { fn window(self) -> Option<&'static str> { match self { Mode::Ui => Some("main"), Mode::Overlay => Some("overlay"), Mode::Keyboard => Some("keyboard"), _ => None } } }

struct Pad { gp: *mut SDL_Gamepad, gyro: bool }

#[derive(Clone, Default, PartialEq)]
struct Frame { btn: [bool; 17], ext: [bool; 6], raw: [bool; 9], share: bool, lt: f32, rt: f32, ax: [f32; 4], gyro: [f32; 3] }

// Порядок кнопок как в стандартном Gamepad API: интерфейс и настройки используют те же номера
const ORDER: [SDL_GamepadButton; 17] = [
    SDL_GAMEPAD_BUTTON_SOUTH, SDL_GAMEPAD_BUTTON_EAST, SDL_GAMEPAD_BUTTON_WEST, SDL_GAMEPAD_BUTTON_NORTH, SDL_GAMEPAD_BUTTON_LEFT_SHOULDER, SDL_GAMEPAD_BUTTON_RIGHT_SHOULDER,
    SDL_GAMEPAD_BUTTON_INVALID, SDL_GAMEPAD_BUTTON_INVALID, SDL_GAMEPAD_BUTTON_BACK, SDL_GAMEPAD_BUTTON_START, SDL_GAMEPAD_BUTTON_LEFT_STICK, SDL_GAMEPAD_BUTTON_RIGHT_STICK,
    SDL_GAMEPAD_BUTTON_DPAD_UP, SDL_GAMEPAD_BUTTON_DPAD_DOWN, SDL_GAMEPAD_BUTTON_DPAD_LEFT, SDL_GAMEPAD_BUTTON_DPAD_RIGHT, SDL_GAMEPAD_BUTTON_GUIDE];

// Лепестки и прочие кнопки, которых нет у обычного геймпада
const EXTRA: [SDL_GamepadButton; 9] = [SDL_GAMEPAD_BUTTON_RIGHT_PADDLE1, SDL_GAMEPAD_BUTTON_LEFT_PADDLE1, SDL_GAMEPAD_BUTTON_RIGHT_PADDLE2, SDL_GAMEPAD_BUTTON_LEFT_PADDLE2,
    SDL_GAMEPAD_BUTTON_MISC2, SDL_GAMEPAD_BUTTON_MISC3, SDL_GAMEPAD_BUTTON_MISC4, SDL_GAMEPAD_BUTTON_MISC5, SDL_GAMEPAD_BUTTON_MISC6];
/// Идёт мини-игра: нужен гироскоп, а режим покоя нет
pub static ARCADE: AtomicBool = AtomicBool::new(false);
/// Какую из шести дополнительных кнопок сейчас назначают, иначе -1
pub static LEARN: AtomicIsize = AtomicIsize::new(-1);
/// Откуда берётся дополнительная кнопка: от самого геймпада или от клавиши, на которую её повесила программа производителя
#[derive(Clone, Copy, PartialEq, Debug)]
enum Src { Pad(usize), Key(i32) }
fn sources() -> [Src; 6] { let c = config::get("ext"); std::array::from_fn(|i| source(&c[i.to_string()], i)) }
fn source(v: &Value, i: usize) -> Src {
    if let Some(k) = v["key"].as_i64().filter(|k| (8..255).contains(k)) { return Src::Key(k as i32) }
    Src::Pad(v["btn"].as_u64().map(|b| b as usize).filter(|b| *b < 9).unwrap_or(i))
}

fn cstr(p: *const std::ffi::c_char) -> String { if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() } }

impl Pad {
    fn frame(&self) -> Frame {
        let mut f = Frame::default();
        unsafe {
            let a = |x| (SDL_GetGamepadAxis(self.gp, x) as f32 / 32767.0).clamp(-1.0, 1.0);
            for (i, b) in ORDER.iter().enumerate() { if *b != SDL_GAMEPAD_BUTTON_INVALID { f.btn[i] = SDL_GetGamepadButton(self.gp, *b) } }
            // «Поделиться» у Xbox Series и Switch. У DualSense на этом месте выключатель микрофона.
            for (i, b) in EXTRA.iter().enumerate() { f.raw[i] = SDL_GetGamepadButton(self.gp, *b) }
            f.share = SDL_GetGamepadType(self.gp) != SDL_GAMEPAD_TYPE_PS5 && SDL_GetGamepadButton(self.gp, SDL_GAMEPAD_BUTTON_MISC1);
            f.lt = a(SDL_GAMEPAD_AXIS_LEFT_TRIGGER); f.rt = a(SDL_GAMEPAD_AXIS_RIGHT_TRIGGER);
            f.btn[6] = f.lt > 0.4; f.btn[7] = f.rt > 0.4;
            f.ax = [a(SDL_GAMEPAD_AXIS_LEFTX), a(SDL_GAMEPAD_AXIS_LEFTY), a(SDL_GAMEPAD_AXIS_RIGHTX), a(SDL_GAMEPAD_AXIS_RIGHTY)];
            if self.gyro { SDL_GetGamepadSensorData(self.gp, SDL_SENSOR_GYRO, f.gyro.as_mut_ptr(), 3); }
        }
        f
    }
    fn info(&self) -> Value {
        unsafe {
            let mut pct = -1;
            let st = SDL_GetGamepadPowerInfo(self.gp, &mut pct);
            let t = SDL_GetGamepadType(self.gp);
            let layout = if t == SDL_GAMEPAD_TYPE_PS3 || t == SDL_GAMEPAD_TYPE_PS4 || t == SDL_GAMEPAD_TYPE_PS5 { "ps" }
                else if t == SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_PRO || t == SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_JOYCON_LEFT || t == SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_JOYCON_RIGHT || t == SDL_GAMEPAD_TYPE_NINTENDO_SWITCH_JOYCON_PAIR { "nin" } else { "xbox" };
            let conn = SDL_GetGamepadConnectionState(self.gp);
            let wired = conn == SDL_JOYSTICK_CONNECTION_WIRED || st == SDL_POWERSTATE_NO_BATTERY || (conn != SDL_JOYSTICK_CONNECTION_WIRELESS && pct < 0);
            let props = SDL_GetGamepadProperties(self.gp);
            let has = |r: std::ops::Range<usize>| EXTRA[r].iter().filter(|b| SDL_GamepadHasButton(self.gp, **b)).count();
            json!({ "paddles": has(0..4), "extras": has(4..9), "vid": SDL_GetGamepadVendor(self.gp), "name": cstr(SDL_GetGamepadName(self.gp)), "layout": layout, "wireless": !wired, "percent": if pct >= 0 { Some(pct) } else { None },
                "charging": st == SDL_POWERSTATE_CHARGING || st == SDL_POWERSTATE_CHARGED, "gyro": SDL_GamepadHasSensor(self.gp, SDL_SENSOR_GYRO),
                "rumble": SDL_GetBooleanProperty(props, SDL_PROP_GAMEPAD_CAP_RUMBLE_BOOLEAN, false) })
        }
    }
}

/// Кривая стика: мёртвая зона, затем плавный рост
fn curve(x: f32, y: f32, dz: f32, power: f32) -> (f32, f32) {
    let m = (x * x + y * y).sqrt();
    if m <= dz { return (0.0, 0.0) }
    let k = ((m.min(1.0) - dz) / (1.0 - dz)).powf(power) / m;
    (x * k, y * k)
}

/// Фильтр дрожания: у почти неподвижного стика сглаживает сильно, при быстром движении почти не вмешивается
fn smooth(prev: f32, raw: f32, dt: f32, power: f32) -> f32 {
    if power <= 0.0 { return raw }
    let hz = (2.0 + 14.0 * (1.0 - power)) + 120.0 * (raw - prev).abs();
    prev + (raw - prev) * (1.0 - (-std::f32::consts::TAU * hz * dt).exp())
}
/// Прокрутка разгоняется, пока стик удерживают: через 0,4 с начинает расти и к 2,4 с становится втрое быстрее
fn boost(held: f32) -> f32 { 1.0 + 2.0 * ((held - 0.4) / 2.0).clamp(0.0, 1.0) }

const WASD: [&str; 4] = ["w", "s", "a", "d"];
const ARROWS: [&str; 4] = ["up", "down", "arrowleft", "arrowright"];
/// Стик как четыре клавиши: восемь направлений, у края срабатывания не дребезжит
fn pushed(v: f32, x: f32, y: f32, was: bool) -> bool {
    let m = (x * x + y * y).sqrt();
    m > if was { 0.3 } else { 0.4 } && v / m > if was { 0.33 } else { 0.4 }
}

fn game_running() -> bool { RUNS.lock().map(|r| r.iter().any(|r| r.seen)).unwrap_or(false) }

/// Тонкая доводка прицела: у края мёртвой зоны игра стик ещё не слышит, а мышь уже едет, медленно и плавно
fn micro(x: f32, y: f32) -> (f32, f32) {
    let m = (x * x + y * y).sqrt();
    let k = ((m - 0.05) / 0.13).clamp(0.0, 1.0) * (1.0 - ((m - 0.28) / 0.17).clamp(0.0, 1.0));
    if k <= 0.0 { (0.0, 0.0) } else { (x / m * k, y / m * k) }
}

/// Настройки программ поменялись: активное окно нужно проверить заново
pub static RECHECK: AtomicBool = AtomicBool::new(false);
/// Лаунчеры, которые сами понимают геймпад. Второй курсор поверх их рамки только мешает.
const OWN_PAD: [&str; 2] = ["redlauncher.exe", "redprelauncher.exe"];
pub fn exe_name(h: isize) -> String { sys::pid_path(sys::hwnd_pid(h)).and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase())).unwrap_or_default() }
pub fn own_pad(exe: &str) -> bool { config::get("padOff")[exe].as_bool().unwrap_or(OWN_PAD.contains(&exe)) }

fn target(forced: bool, mute: isize, cache: &mut (isize, bool, bool), run: &mut Option<String>, play: &mut Option<play::Layout>) -> Mode {
    if KEYBOARD.load(Relaxed) { return Mode::Keyboard }
    let h = sys::fg();
    if h != 0 && h == MAIN.load(Relaxed) { return Mode::Ui }
    // оверлей не забирает фокус, поэтому смотрим не на активное окно, а на то, открыт ли он
    if OVERLAY.load(Relaxed) != 0 { return if WEB.load(Relaxed) { Mode::Web } else { Mode::Overlay } }
    if h != 0 && h == mute { return Mode::Off }
    if forced { return Mode::Desktop }
    // игру могли заметить уже после появления её окна, поэтому решение пересматривается каждую секунду
    static SEEN: AtomicU64 = AtomicU64::new(0);
    let fresh = cache.0 != h || RECHECK.swap(false, Relaxed);
    if fresh || clock().saturating_sub(SEEN.load(Relaxed)) > 1000 {
        SEEN.store(clock(), Relaxed);
        *run = sys::pid_path(sys::hwnd_pid(h)).and_then(|p| runs().into_iter().find(|r| sys::inside(&p, &r.dir))).map(|r| r.id);
        *play = run.as_deref().and_then(play::layout);
        let alone = run.is_none() && own_pad(&exe_name(h));
        // стрелку мыши убираем в угол, чтобы она не выделяла свой пункт
        if alone && fresh { let r = sys::monitor_rect(sys::monitor_of(h)); snap::put(r.right - 1, r.bottom - 1) }
        *cache = (h, run.is_some() || alone, cache.2 && cache.0 == h);
    }
    if play.is_some() { return Mode::Game }
    // окно может стать полноэкранным уже после появления, поэтому размер проверяется каждый раз
    cache.2 = cache.1 || sys::looks_like_game(h);
    if cache.2 { Mode::Off } else { Mode::Desktop }
}

pub fn run(app: AppHandle) {
    let (tx, rx) = mpsc::channel();
    let _ = TX.set(tx);
    clock();
    unsafe {
        for (k, v) in [(SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, c"1"), (SDL_HINT_JOYSTICK_THREAD, c"1"), (SDL_HINT_NO_SIGNAL_HANDLERS, c"1")] { SDL_SetHint(k, v.as_ptr()); }
        if !SDL_Init(SDL_INIT_GAMEPAD) { eprintln!("SDL: {}", cstr(SDL_GetError())); return }
        for m in config::get("padMappings").as_array().into_iter().flatten().filter_map(|m| m.as_str()) { add_mapping(m) }
    }
    #[cfg(feature = "virtualpad")]
    unsafe { virtual_pad() }
    let mut open: HashMap<u32, Pad> = HashMap::new();
    let mut active = 0u32;
    let mut raw: Option<(u32, *mut SDL_Joystick)> = None;
    let mut raw_prev = String::new();
    let (mut scan, mut power, mut modes) = (None::<Instant>, None::<Instant>, None::<Instant>);
    let (mut mode, mut armed, mut forced, mut cache) = (Mode::Desktop, false, false, (0, false, false));
    let (mut prev, mut sent) = (Frame::default(), Frame::default());
    let mut held: [Option<String>; 17] = Default::default();
    let mut next_rep: [Option<Instant>; 17] = [None; 17];
    let (mut fx, mut fy, mut wx, mut wy) = (0f32, 0f32, 0f32, 0f32);
    let (mut soft, mut scroll_held) = ([0f32; 4], 0f32);
    let mut mute = 0isize; // окно, в котором мышь отключили двумя стиками
    let (mut run_id, mut aim, mut keys) = (None::<String>, false, None::<play::Layout>);
    let (mut dirs, mut told): ([[bool; 4]; 2], String) = ([[false; 4]; 2], String::new()); // зажатые направления стиков; игра, о которой уже сказали
    let (mut moved, mut glide) = (false, None::<(i32, i32, Instant)>);
    let (mut bias, mut calib): ([f32; 3], Option<(Instant, [f32; 3], u32)>) = ([0.0; 3], None);
    let (mut share_at, mut view_used) = (None::<Instant>, false);
    let (mut combo, mut combo_used) = (None::<Instant>, false);
    let mut low_warned: HashMap<u32, bool> = HashMap::new();
    let mut src = sources();
    let (mut keys_were, mut learn_t): (Vec<bool>, Option<Instant>) = (vec![], None);
    let mut ext_held: [Option<String>; 6] = Default::default();
    let mut last = Instant::now();
    let mut last_emit = Instant::now();

    loop {
        let now = Instant::now();
        let dt = (now - last).as_secs_f32().min(0.05);
        last = now;
        unsafe { SDL_PumpEvents(); SDL_UpdateGamepads(); let mut e = SDL_Event::default(); while SDL_PollEvent(&mut e) {} }

        // подключение и отключение
        if scan.is_none_or(|t| t.elapsed() > Duration::from_millis(800)) {
            scan = Some(now);
            let mut changed = false;
            unsafe {
                let mut n = 0;
                let l = SDL_GetJoysticks(&mut n);
                let ids: Vec<SDL_JoystickID> = if l.is_null() { vec![] } else { std::slice::from_raw_parts(l, n as usize).to_vec() };
                SDL_free(l as *mut _);
                open.retain(|id, p| { let keep = ids.iter().any(|i| i.0 == *id) && SDL_GamepadConnected(p.gp); if !keep { SDL_CloseGamepad(p.gp); changed = true } keep });
                if raw.is_some_and(|r| !ids.iter().any(|i| i.0 == r.0) || SDL_IsGamepad(SDL_JoystickID(r.0))) { SDL_CloseJoystick(raw.take().unwrap().1); changed = true }
                for id in ids {
                    if open.contains_key(&id.0) { continue }
                    if SDL_IsGamepad(id) {
                        let gp = SDL_OpenGamepad(id);
                        if !gp.is_null() { open.insert(id.0, Pad { gp, gyro: false }); active = id.0; changed = true; }
                    } else if raw.is_none() {
                        let j = SDL_OpenJoystick(id);
                        if !j.is_null() { raw = Some((id.0, j)); changed = true; }
                    }
                }
            }
            if !open.contains_key(&active) { active = open.keys().next().copied().unwrap_or(0) }
            // датчик включаем только когда он нужен: он тратит заряд
            let want = TEST.load(Relaxed) || ARCADE.load(Relaxed) || config::on("gyroMouse") || config::on("gyroGames");
            for p in open.values_mut() { if p.gyro != want { unsafe { p.gyro = want && SDL_GamepadHasSensor(p.gp, SDL_SENSOR_GYRO) && SDL_SetGamepadSensorEnabled(p.gp, SDL_SENSOR_GYRO, true); if !want { SDL_SetGamepadSensorEnabled(p.gp, SDL_SENSOR_GYRO, false); } } } }
            if changed || power.is_none_or(|t| t.elapsed() > Duration::from_secs(15)) {
                power = Some(now);
                let mut v: Vec<Value> = vec![];
                for (id, p) in &open {
                    let mut i = p.info();
                    i["active"] = (*id == active).into();
                    let low = i["wireless"] == true && i["charging"] == false && i["percent"].as_i64().is_some_and(|x| x <= 15);
                    if low && !low_warned.get(id).copied().unwrap_or(false) {
                        let _ = app.emit("low-battery", &i);
                        if mode != Mode::Ui { unsafe { SDL_RumbleGamepad(p.gp, 0x5000, 0x5000, 600); } }
                    }
                    low_warned.insert(*id, low);
                    v.push(i);
                }
                if let Some((_, j)) = raw { unsafe { let g = SDL_GetJoystickGUID(j); let mut b = [0 as std::ffi::c_char; 33]; SDL_GUIDToString(g, b.as_mut_ptr(), 33);
                    v.push(json!({ "name": cstr(SDL_GetJoystickName(j)), "unknown": true, "guid": cstr(b.as_ptr()), "wireless": false })); } }
                if let Ok(mut p) = PADS.lock() { *p = v.clone() }
                let _ = app.emit("pads", v);
            }
        }

        while let Ok(c) = rx.try_recv() {
            match c {
                Cmd::Rumble { low, high, ms } => if let Some(p) = open.get(&active) { unsafe { SDL_RumbleGamepad(p.gp, (low.clamp(0.0, 1.0) * 65535.0) as u16, (high.clamp(0.0, 1.0) * 65535.0) as u16, ms); } },
                Cmd::Calibrate => calib = Some((now, [0.0; 3], 0)),
                Cmd::Mapping(m) => { add_mapping(&m); scan = None }
            }
        }

        // незнакомый геймпад: показываем сырые нажатия мастеру настройки
        if let Some((_, j)) = raw { if TEST.load(Relaxed) { let s = unsafe { raw_pressed(j) }; if s != raw_prev { let _ = app.emit_to("main", "raw", &s); raw_prev = s; } } }

        if open.is_empty() { sleep(Duration::from_millis(if raw.is_some() { 15 } else { 120 })); continue }

        // управляет тот геймпад, на котором нажали последним
        let mut f = Frame::default();
        for (id, p) in &open {
            let g = p.frame();
            let used = g.btn.iter().any(|b| *b) || g.raw[..4].iter().any(|b| *b) || g.ax.iter().any(|a| a.abs() > 0.5);
            if *id == active || (used && !f.btn.iter().any(|b| *b)) { if used { active = *id } f = g; }
        }
        for (i, s) in src.iter().enumerate() { f.ext[i] = match s { Src::Pad(n) => f.raw[*n], Src::Key(k) => input::is_down_code(*k) } }
        if ARCADE.load(Relaxed) || f.btn.iter().any(|b| *b) || f.ext.iter().any(|b| *b) || f.ax.iter().any(|a| a.abs() > 0.35) { LAST_USE.store(clock(), Relaxed) }

        if let Some((t, sum, n)) = &mut calib {
            for i in 0..3 { sum[i] += f.gyro[i] } *n += 1;
            if t.elapsed() > Duration::from_millis(1500) { let k = *n as f32; bias = [sum[0] / k, sum[1] / k, sum[2] / k]; calib = None; let _ = app.emit_to("main", "calibrated", ()); }
        }
        for i in 0..3 { f.gyro[i] -= bias[i]; if f.gyro[i].abs() < 0.015 { f.gyro[i] = 0.0 } }

        // назначение дополнительной кнопки: ждём первое новое нажатие на геймпаде или клавиатуре
        let slot = LEARN.load(Relaxed);
        if (0..6).contains(&slot) {
            let t = *learn_t.get_or_insert(now);
            let keys: Vec<bool> = (0..255).map(|k| k >= 8 && !(0x10..=0x12).contains(&k) && input::is_down_code(k)).collect();
            if keys_were.is_empty() { keys_were = keys.clone() }
            let found = (0..9).find(|i| f.raw[*i] && !prev.raw[*i]).map(|i| json!({ "btn": i }))
                .or_else(|| (0..255).find(|k| keys[*k] && !keys_were[*k]).map(|k| json!({ "key": k })));
            let common = (0..16).find(|i| f.btn[*i] && !prev.btn[*i]);
            keys_were = keys;
            let out = if t.elapsed() < Duration::from_millis(250) { None }
                else if let Some(v) = found { if let Value::Object(p) = json!({ "ext": { slot.to_string(): null } }) { config::patch(&p) } if let Value::Object(p) = json!({ "ext": { slot.to_string(): v.clone() } }) { config::patch(&p) } Some(json!({ "slot": slot, "src": v })) }
                else if let Some(b) = common { Some(json!({ "slot": slot, "same": b })) }
                else if t.elapsed() > Duration::from_secs(12) { Some(json!({ "slot": slot, "late": true })) } else { None };
            if let Some(o) = out { LEARN.store(-1, Relaxed); src = sources(); let _ = app.emit_to("main", "ext-learned", o); }
            prev = f; sleep(Duration::from_millis(8)); continue
        } else if learn_t.is_some() { learn_t = None; keys_were = vec![]; armed = false }

        // кому сейчас отдавать нажатия
        if modes.is_none_or(|t| t.elapsed() > Duration::from_millis(100)) {
            modes = Some(now);
            src = sources();
            let m = target(forced, mute, &mut cache, &mut run_id, &mut keys);
            aim = m == Mode::Off && run_id.as_ref().is_some_and(|i| config::get("aimGames")[i] == true);
            if m == Mode::Game && run_id.as_ref().is_some_and(|i| *i != told) { told = run_id.clone().unwrap_or_default(); if let Some(l) = &keys { if sys::stronger(sys::fg()) { crate::hud::toast("Игра запущена от имени администратора. Запустите JoyDock так же, иначе геймпад в ней не сработает") } else { crate::hud::toast(&format!("Управление геймпадом: {}", play::title(l.kind))) } } }
            if m != mode {
                for h in &mut ext_held { if let Some(a) = h.take() { input::grip(&a, false); } }
                for h in &mut held { if let Some(a) = h.take() { input::grip(&a, false); } }
                for d in dirs.iter_mut() { for (k, on) in d.iter_mut().enumerate() { if std::mem::take(on) { for set in [WASD, ARROWS] { if input::code(set[k]).is_some_and(input::is_down) { input::grip(set[k], false) } } } } }
                next_rep = [None; 17];
                mode = m; armed = false; sent = Frame::default();
                if !matches!(m, Mode::Desktop | Mode::Off | Mode::Game) { forced = false }
                let _ = app.emit("pad-reset", ());
            }
        }
        let any = f.btn.iter().any(|b| *b);
        PRESSED.store(any || f.ax.iter().any(|a| a.abs() > 0.4), Relaxed);
        if !armed && !any { armed = true; prev = f.clone() }

        // центральная кнопка либо «Вид» + «Меню» вызывают JoyDock из любой программы
        let both = f.btn[8] && f.btn[9];
        if both { let t = *combo.get_or_insert(now); if !combo_used && t.elapsed() > Duration::from_millis(500) { combo_used = true; crate::summon(&app); } } else { combo = None; combo_used = false }
        if armed && f.btn[16] && !prev.btn[16] && !matches!(mode, Mode::Ui) { crate::summon(&app) }
        // съёмка: «Поделиться» коротко — скриншот, долго — запись. То же самое «Вид» + Y и «Вид» + X.
        if config::on("shareKeys") {
            match (f.share, share_at) {
                (true, None) => share_at = Some(now),
                (true, Some(t)) if t.elapsed() > Duration::from_millis(650) && t.elapsed() < Duration::from_secs(60) => { share_at = Some(now - Duration::from_secs(100)); crate::capture::toggle(&app) }
                (false, Some(t)) => { share_at = None; if t.elapsed() < Duration::from_millis(650) { crate::shot_async(&app) } }
                _ => {}
            }
            if armed && f.btn[8] && matches!(mode, Mode::Off | Mode::Desktop | Mode::Game) {
                if f.btn[3] && !prev.btn[3] { view_used = true; crate::shot_async(&app) }
                if f.btn[2] && !prev.btn[2] { view_used = true; crate::capture::toggle(&app) }
            }
        }
        if both { view_used = true }
        // два стика вместе: включить мышь там, где она отключена автоматически
        if armed && f.btn[10] && f.btn[11] && !(prev.btn[10] && prev.btn[11]) && matches!(mode, Mode::Off | Mode::Desktop | Mode::Game) { if mode == Mode::Off { forced = keys.is_none(); mute = 0 } else { forced = false; mute = sys::fg() } modes = None; unsafe { SDL_RumbleGamepad(open[&active].gp, 0x4000, 0x4000, 120); } }

        // лепестки: в раскладке игры свои клавиши, на рабочем столе и в обычных играх свои действия
        if armed && matches!(mode, Mode::Desktop | Mode::Game | Mode::Off) {
            for i in 0..6 {
                if f.ext[i] && !prev.ext[i] {
                    let act = match (&keys, mode) { (Some(l), Mode::Game) => l.map[16 + i].clone(), (_, Mode::Desktop) => config::get("map")[(17 + i).to_string()].as_str().unwrap_or("none").into(), _ => config::get("extGame")[i.to_string()].as_str().unwrap_or("none").to_string() };
                    match act.as_str() {
                        "none" | "precise" => {}
                        "joydock" => crate::summon(&app), "keyboard" => crate::keyboard(&app, true), "shot" => crate::shot_async(&app), "record" => crate::capture::toggle(&app),
                        a if input::holds(a) => { input::grip(a, true); ext_held[i] = Some(act) }
                        a => input::tap(a),
                    }
                } else if !f.ext[i] { if let Some(a) = ext_held[i].take() { input::grip(&a, false) } }
            }
        }

        let idle_wait = match mode {
            Mode::Ui | Mode::Overlay | Mode::Keyboard => {
                let q = |v: f32| (v * 100.0).round() / 100.0;
                let mut s = f.clone();
                s.ax = s.ax.map(q); s.lt = q(s.lt); s.rt = q(s.rt); s.gyro = s.gyro.map(|v| (v * 1000.0).round() / 1000.0);
                if !TEST.load(Relaxed) && !ARCADE.load(Relaxed) { s.gyro = [0.0; 3] }
                s.raw = [false; 9];
                if armed && s != sent && (s.btn != sent.btn || s.ext != sent.ext || last_emit.elapsed() > Duration::from_millis(if ARCADE.load(Relaxed) { 7 } else { 15 })) {
                    let _ = app.emit_to(mode.window().unwrap_or("main"), "pad", json!({ "b": s.btn, "lt": s.lt, "rt": s.rt, "a": s.ax, "g": s.gyro, "e": s.ext }));
                    sent = s; last_emit = now;
                }
                if ARCADE.load(Relaxed) { 4 } else { 8 }
            }
            // сайт в оверлее: курсор рисует и двигает сам JoyDock, мышь Windows и игра не участвуют
            Mode::Web if armed && !both => {
                let p = |i: usize| f.btn[i] && !prev.btn[i];
                let up = |i: usize| !f.btn[i] && prev.btn[i];
                let (x, y) = curve(f.ax[0], f.ax[1], 0.14, 1.7);
                let (sx, sy) = curve(f.ax[2], f.ax[3], 0.16, 1.5);
                let hat = |i: usize| f.btn[i] as i32 as f32;
                scroll_held = if sx != 0.0 || sy != 0.0 || f.btn[12] || f.btn[13] { scroll_held + dt } else { 0.0 };
                let sp = config::num("dpi") * dt;
                fx += x * sp; fy += y * sp;
                let k = 1100.0 * boost(scroll_held) * dt;
                wx += sx * k; wy += (sy + hat(13) - hat(12)) * k;
                let down = p(0) || p(7);
                let lift = (up(0) || up(7)) && !f.btn[0] && !f.btn[7];
                if down || lift || last_emit.elapsed() > Duration::from_millis(15) && (fx != 0.0 || fy != 0.0 || wx != 0.0 || wy != 0.0) {
                    crate::web_pad(&app, fx, fy, wx, wy, down, lift);
                    fx = 0.0; fy = 0.0; wx = 0.0; wy = 0.0; last_emit = now;
                }
                if p(1) { crate::web_back(&app) }
                if p(2) { crate::keyboard(&app, true) }
                if p(3) { crate::close_web(&app) }
                8
            }
            Mode::Desktop if armed && !both => {
                let map = config::get("map");
                let mut precise = false;
                for i in 0..16 {
                    let act = map[i.to_string()].as_str().unwrap_or("none");
                    if act == "precise" { precise |= f.btn[i]; continue }
                    // «Вид» срабатывает при отпускании, чтобы сочетания с ним не открывали «Пуск»
                    if i == 8 { if !f.btn[8] && prev.btn[8] && !view_used { if act == "joydock" { crate::summon(&app) } else if act == "keyboard" { crate::keyboard(&app, true) } else if !input::hold(act, true) { input::tap(act) } else { input::hold(act, false); } } continue }
                    if (i == 2 || i == 3) && f.btn[8] && config::on("shareKeys") { continue }
                    if f.btn[i] && !prev.btn[i] {
                        if (i == 10 || i == 11) && f.btn[10] && f.btn[11] { continue }
                        if act == "keyboard" { crate::keyboard(&app, true) }
                        else if act == "joydock" { crate::summon(&app) }
                        else if input::hold(act, true) { held[i] = Some(act.into()) }
                        else { input::tap(act); if matches!(act, "nextwin" | "prevwin" | "taskview" | "nexttab" | "prevtab" | "desktop") && config::on("navVib") { unsafe { SDL_RumbleGamepad(open[&active].gp, 0, 0x3800, 45); } } if input::repeats(act) { next_rep[i] = Some(now + Duration::from_millis(400)) } }
                    } else if !f.btn[i] {
                        if let Some(a) = held[i].take() { input::hold(&a, false); }
                        next_rep[i] = None;
                    } else if next_rep[i].is_some_and(|t| now >= t) { input::tap(act); next_rep[i] = Some(now + Duration::from_millis(45)) }
                }
                let dz = config::num("deadzone") / 100.0;
                let sm = config::num("smooth") / 100.0;
                for i in 0..4 { soft[i] = smooth(soft[i], f.ax[i], dt, sm) }
                let (x, y) = curve(soft[0], soft[1], dz, 1.0 + config::num("accel") / 50.0);
                let magnet = config::on("aimBtn");
                // на кнопках и ссылках курсор едет медленнее, чтобы не проскакивать мимо
                let slow = if magnet && snap::over() { 1.0 - 0.8 * (config::num("aimForce") / 100.0).clamp(0.0, 1.0) } else { 1.0 };
                let sp = 1.25 * config::num("dpi") * slow * if precise { 0.3 } else { 1.0 } * dt;
                if x != 0.0 || y != 0.0 { snap::MOVING.store(clock(), Relaxed); moved = true; glide = None }
                else if moved { moved = false; if magnet { let (cx, cy) = snap::cursor(); glide = snap::center(cx, cy).map(|c| (c.0, c.1, now)) } }
                if any { glide = None }
                // стик отпустили на мелкой кнопке: мягко доезжаем до её середины
                if let Some((gx, gy, t)) = glide { let (cx, cy) = snap::cursor(); let step = |d: i32| if d.abs() <= 3 { d } else { d / 4 }; if (cx, cy) == (gx, gy) || t.elapsed() > Duration::from_millis(260) { glide = None } else { snap::put(cx + step(gx - cx), cy + step(gy - cy)) } }
                fx += x * sp; fy += y * sp;
                if precise && config::on("gyroMouse") { let (gx, gy) = gyro(&f, dt); fx += gx; fy += gy }
                flush(&mut fx, &mut fy);
                let (sx, sy) = curve(soft[2], soft[3], dz.max(0.15), 1.6);
                scroll_held = if sx != 0.0 || sy != 0.0 { scroll_held + dt } else { 0.0 };
                let ws = 2000.0 * boost(scroll_held) * config::num("scroll") / 100.0 * dt;
                wx += sx * ws; wy -= sy * ws;
                let (a, b) = (wx as i32 / 20 * 20, wy as i32 / 20 * 20); // мелкие порции: прокрутка плавная
                wx -= a as f32; wy -= b as f32;
                input::wheel(b, a);
                if x != 0.0 || y != 0.0 || sx != 0.0 || sy != 0.0 || precise { 4 } else { 8 }
            }
            Mode::Game if armed && !both && keys.is_some() => {
                let l = keys.as_ref().unwrap();
                let mut precise = false;
                for i in 0..16 {
                    let act = l.map[i].as_str();
                    if act == "none" { continue }
                    if act == "precise" { precise |= f.btn[i]; continue }
                    if i == 8 { if !f.btn[8] && prev.btn[8] && !view_used { input::grip(act, true); sleep(Duration::from_millis(40)); input::grip(act, false) } continue }
                    if (i == 2 || i == 3) && f.btn[8] && config::on("shareKeys") { continue }
                    if f.btn[i] && !prev.btn[i] {
                        if (i == 10 || i == 11) && f.btn[10] && f.btn[11] { continue }
                        input::grip(act, true); held[i] = Some(act.into());
                    } else if !f.btn[i] { if let Some(a) = held[i].take() { input::grip(&a, false) } }
                }
                let dz = config::num("deadzone") / 100.0;
                for i in 0..4 { soft[i] = smooth(soft[i], f.ax[i], dt, config::num("smooth") / 200.0) }
                let mut busy = false;
                for (n, kind) in [l.ls, l.rs].into_iter().enumerate() {
                    let (rx, ry) = (f.ax[n * 2], f.ax[n * 2 + 1]);
                    match kind {
                        Stick::Cursor => { let (x, y) = curve(soft[n * 2], soft[n * 2 + 1], dz, 1.0 + config::num("accel") / 50.0); let k = 1.25 * config::num("dpi") * if precise { 0.3 } else { 1.0 } * dt; fx += x * k; fy += y * k; busy |= x != 0.0 || y != 0.0 }
                        Stick::Look => { let (x, y) = curve(soft[n * 2], soft[n * 2 + 1], dz.max(0.08), 1.8); let k = 1600.0 * config::num("lookSens") / 100.0 * if f.lt > 0.4 { 0.55 } else { 1.0 } * dt; fx += x * k; fy += y * k * 0.75; busy |= x != 0.0 || y != 0.0 }
                        Stick::Wheel => { let (_, y) = curve(soft[n * 2], soft[n * 2 + 1], dz.max(0.2), 1.4); wy -= y * 1400.0 * dt; let k = wy as i32 / 120 * 120; wy -= k as f32; input::wheel(k, 0) }
                        Stick::Wasd | Stick::Arrows => {
                            let set = if kind == Stick::Wasd { WASD } else { ARROWS };
                            for (k, v) in [-ry, ry, -rx, rx].into_iter().enumerate() {
                                let on = pushed(v, rx, ry, dirs[n][k]);
                                if on != dirs[n][k] { dirs[n][k] = on; if !(kind == Stick::Arrows && f.btn[12 + k]) { input::grip(set[k], on) } }
                            }
                        }
                    }
                }
                if f.lt > 0.3 && config::on("gyroGames") { let (gx, gy) = gyro(&f, dt); fx += gx; fy += gy; busy = true }
                flush(&mut fx, &mut fy);
                if busy { 4 } else { 6 }
            }
            Mode::Off if armed && f.lt > 0.3 && (aim || config::on("gyroGames")) => {
                if config::on("gyroGames") { let (gx, gy) = gyro(&f, dt); fx += gx; fy += gy }
                if aim { for i in 2..4 { soft[i] = smooth(soft[i], f.ax[i], dt, 0.7) } let (mx, my) = micro(soft[2], soft[3]); let k = 220.0 * config::num("aimSens") / 100.0 * dt; fx += mx * k; fy += my * k }
                flush(&mut fx, &mut fy);
                4
            }
            Mode::Off => if game_running() { 25 } else { 15 },
            _ => 8,
        };
        if !f.btn[8] { view_used = false }
        if armed { prev = f }
        sleep(Duration::from_millis(idle_wait));
    }
}

fn gyro(f: &Frame, dt: f32) -> (f32, f32) {
    let k = 900.0 * config::num("gyroSens") / 100.0 * dt;
    (-f.gyro[1] * k, -f.gyro[0] * k * if config::on("gyroInvert") { -1.0 } else { 1.0 })
}
fn flush(x: &mut f32, y: &mut f32) { let (a, b) = (x.trunc(), y.trunc()); *x -= a; *y -= b; input::move_by(a as i32, b as i32); }

fn add_mapping(m: &str) { if let Ok(c) = CString::new(m) { unsafe { SDL_AddGamepadMapping(c.as_ptr()); } } }

/// Что нажато на незнакомом геймпаде, в обозначениях SDL: b0, h0.1, a2 или -a1
unsafe fn raw_pressed(j: *mut SDL_Joystick) -> String {
    unsafe {
        for i in 0..SDL_GetNumJoystickButtons(j) { if SDL_GetJoystickButton(j, i) { return format!("b{i}") } }
        for i in 0..SDL_GetNumJoystickHats(j) { let h = SDL_GetJoystickHat(j, i); if h != 0 { return format!("h{i}.{h}") } }
        for i in 0..SDL_GetNumJoystickAxes(j) {
            let v = SDL_GetJoystickAxis(j, i) as i32;
            let mut z = 0i16;
            let start = if SDL_GetJoystickAxisInitialState(j, i, &mut z) { z as i32 } else { 0 };
            if (v - start).abs() > 20000 { return if start < -20000 { format!("a{i}") } else if v > start { format!("+a{i}") } else { format!("-a{i}") } }
        }
        String::new()
    }
}

/// Сценарий проверки: стик вправо, стик вниз, левый клик. Координаты курсора пишутся в padtest.txt
#[cfg(feature = "virtualpad")]
unsafe fn virtual_pad() {
    use windows::Win32::{Foundation::POINT, UI::{Input::KeyboardAndMouse::GetAsyncKeyState, WindowsAndMessaging::{GetCursorPos, SetCursorPos}}};
    let mut d = SDL_VirtualJoystickDesc::default();
    d.r#type = SDL_JOYSTICK_TYPE_GAMEPAD.0 as u16; d.naxes = 6; d.nbuttons = 15; d.button_mask = 0x7fff; d.axis_mask = 0x3f;
    let j = unsafe { SDL_OpenJoystick(SDL_AttachVirtualJoystick(&d)) } as usize;
    std::thread::spawn(move || unsafe {
        let j = j as *mut SDL_Joystick;
        let pos = || { let mut p = POINT::default(); let _ = GetCursorPos(&mut p); (p.x, p.y) };
        for a in [4, 5] { SDL_SetJoystickVirtualAxis(j, a, i16::MIN); }
        let mut log = format!("joystick {}\n", !j.is_null());
        sleep(Duration::from_secs(4)); let _ = SetCursorPos(200, 200);
        let mut step = |n: &str, f: &dyn Fn(bool), ms: u64| { let a = pos(); f(true); sleep(Duration::from_millis(ms)); let k = GetAsyncKeyState(1) < 0; f(false); sleep(Duration::from_millis(200)); log += &format!("{n}: {a:?} -> {:?}, левая кнопка {k}\n", pos()); };
        step("стик вправо", &|on| { SDL_SetJoystickVirtualAxis(j, 0, if on { 32767 } else { 0 }); }, 300);
        step("стик вниз", &|on| { SDL_SetJoystickVirtualAxis(j, 1, if on { 32767 } else { 0 }); }, 300);
        step("в мёртвой зоне", &|on| { SDL_SetJoystickVirtualAxis(j, 0, if on { 3000 } else { 0 }); }, 300);
        step("LT + стик влево", &|on| { SDL_SetJoystickVirtualAxis(j, 4, if on { 32767 } else { i16::MIN }); SDL_SetJoystickVirtualAxis(j, 0, if on { -32767 } else { 0 }); }, 300);
        step("RT", &|on| { SDL_SetJoystickVirtualAxis(j, 5, if on { 32767 } else { i16::MIN }); }, 300);
        // игра без поддержки геймпада: папка game рядом, раскладка «Ходьба и обзор»
        let dir = std::env::current_dir().unwrap_or_default().join("game");
        if dir.is_dir() {
            // как в жизни: раскладка уже известна, окно игры на экране, а сама игра замечена чуть позже
            if let serde_json::Value::Object(p) = json!({ "play": { "test": { "kind": "look" } } }) { config::patch(&p) }
            play::learn("test", &dir);
            for _ in 0..3 { let p = pos(); let h = windows::Win32::UI::WindowsAndMessaging::GetAncestor(windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(POINT { x: p.0, y: p.1 }), windows::Win32::UI::WindowsAndMessaging::GA_ROOT); if sys::hwnd_pid(h.0 as isize) == std::process::id() { sys::hide_window(h.0 as isize); sleep(Duration::from_millis(400)); } }
            for w in sys::game_windows(&dir) { sys::focus(w) } sleep(Duration::from_millis(1500));
            if let Ok(mut r) = RUNS.lock() { r.push(Run { id: "test".into(), name: "test".into(), dir: dir.clone(), seen: true, front: true, at: Instant::now(), secs: 0 }) }
            sleep(Duration::from_millis(2500));
            let down = |k: i32| GetAsyncKeyState(k) < 0;
            let mut l = format!("игра впереди: {}\n", sys::pid_path(sys::hwnd_pid(sys::fg())).is_some_and(|p| sys::inside(&p, &dir)));
            let axis = |a, v| { SDL_SetJoystickVirtualAxis(j, a, v); sleep(Duration::from_millis(250)); };
            axis(1, -32767); l += &format!("стик вверх: W={} S={}\n", down(0x57), down(0x53)); axis(0, 32767); l += &format!("по диагонали: W={} D={}\n", down(0x57), down(0x44)); axis(0, 0); axis(1, 0); l += &format!("отпустили: W={} D={}\n", down(0x57), down(0x44));
            let p0 = pos(); axis(2, 32767); axis(2, 0); l += &format!("правый стик: {p0:?} -> {:?}\n", pos());
            { let mut r = windows::Win32::Foundation::RECT::default(); let _ = windows::Win32::UI::WindowsAndMessaging::GetWindowRect(windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow(), &mut r); let _ = SetCursorPos((r.left + r.right) / 2, (r.top + r.bottom) / 2); sleep(Duration::from_millis(200)); }
            { use windows::Win32::UI::WindowsAndMessaging::*; let (x, y) = pos(); let h = GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT); let mut c = [0u16; 80]; let n = GetClassNameW(h, &mut c); let mut r = windows::Win32::Foundation::RECT::default(); let _ = GetWindowRect(h, &mut r); l += &format!("под курсором {:?} {:?} {:?} main {}\n", String::from_utf16_lossy(&c[..n as usize]), sys::title(h.0 as isize), (r.left, r.top, r.right, r.bottom), h.0 as isize == MAIN.load(Relaxed)); if sys::hwnd_pid(h.0 as isize) == std::process::id() { sys::hide_window(h.0 as isize); sleep(Duration::from_millis(500)); for w in sys::game_windows(&dir) { sys::focus(w) } sleep(Duration::from_millis(500)); } }
            l += &format!("перед RT впереди {:?}, курсор {:?}\n", exe_name(sys::fg()), pos());
            axis(5, 32767); l += &format!("RT: левая кнопка {}, впереди {:?}, игр {}\n", down(1), exe_name(sys::fg()), runs().len()); axis(5, i16::MIN); l += &format!("RT отпущен: {}\n", down(1));
            SDL_SetJoystickVirtualButton(j, 0, true); sleep(Duration::from_millis(200)); l += &format!("A: пробел {}\n", down(0x20)); SDL_SetJoystickVirtualButton(j, 0, false); sleep(Duration::from_millis(200));
            axis(1, -32767); for b in [7, 8] { SDL_SetJoystickVirtualButton(j, b, true); } sleep(Duration::from_millis(300)); for b in [7, 8] { SDL_SetJoystickVirtualButton(j, b, false); } sleep(Duration::from_millis(300)); l += &format!("оба стика, управление выключено: W={}\n", down(0x57)); axis(1, 0);
            let _ = std::fs::write("padtest.txt", log + &l); return
        }
        // фоновая игра: ждём, пока её заметят, сворачиваем кнопками «Вид» + «Меню», возвращаем и закрываем
        for _ in 0..25 { if runs().iter().any(|r| r.seen) { break } sleep(Duration::from_secs(1)) }
        if let Some(r) = runs().into_iter().find(|r| r.seen) {
            use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::IsIconic};
            let w = sys::game_windows(&r.dir); let min = || IsIconic(HWND(w[0] as *mut _)).as_bool();
            log += &format!("игра {} окон {}\n", r.name, w.len());
            sys::focus(w[0]); sleep(Duration::from_secs(7)); log += &format!("на экране, секунд: {}\n", runs()[0].secs);
            for b in [4, 3] { SDL_SetJoystickVirtualButton(j, b, true); sleep(Duration::from_millis(120)); } for b in [3, 4] { SDL_SetJoystickVirtualButton(j, b, false); }
            sleep(Duration::from_millis(2500)); log += &format!("скриншотов: {}\n", crate::capture::list().iter().filter(|x| x["video"] == false).map(|x| x["name"].to_string()).collect::<Vec<_>>().join(", "));
            for b in [4, 6] { SDL_SetJoystickVirtualButton(j, b, true); } sleep(Duration::from_millis(800)); for b in [4, 6] { SDL_SetJoystickVirtualButton(j, b, false); }
            sleep(Duration::from_millis(500)); log += &format!("свёрнута: {}\n", min());
            sys::focus(w[0]); sleep(Duration::from_millis(500)); log += &format!("вернулась: {}\n", !min());
            sys::close_window(w[0]); sleep(Duration::from_secs(16)); log += &format!("осталось игр: {}, время: {}\n", runs().len(), crate::config::get("stats"));
        } else { log += "игра не замечена\n" }
        log += &format!("pads: {}\n", serde_json::to_string(&pads()).unwrap_or_default());
        let _ = std::fs::write("padtest.txt", log);
    });
}

#[cfg(test)]
mod tests {
    #[test] fn extra_sources() { use super::{source, Src}; use serde_json::json; assert_eq!(source(&json!(null), 1), Src::Pad(1)); assert_eq!(source(&json!({ "key": 120 }), 0), Src::Key(120)); assert_eq!(source(&json!({ "btn": 6 }), 4), Src::Pad(6)); assert_eq!(source(&json!({ "btn": 77, "key": 3 }), 4), Src::Pad(4)) }
    use super::{boost, curve, micro, pushed, smooth};
    #[test] fn stick_as_keys() { let d = |x: f32, y: f32| [-y, y, -x, x].map(|v| pushed(v, x, y, false)); assert_eq!(d(0.0, -1.0), [true, false, false, false]); assert_eq!(d(0.7, 0.7), [false, true, false, true]); assert_eq!(d(0.2, 0.1), [false; 4]); assert_eq!(d(1.0, 0.2), [false, false, false, true]); assert!(pushed(0.35, 0.35, 0.0, true)) }
    #[test] fn fine_aim_only_near_center() { assert_eq!(micro(0.0, 0.0), (0.0, 0.0)); assert_eq!(micro(1.0, 0.0), (0.0, 0.0)); assert!(micro(0.2, 0.0).0 > 0.9 && micro(0.08, 0.0).0 < 0.4 && micro(-0.2, 0.0).0 < 0.0) }
    #[test] fn jitter_is_reduced_but_flicks_are_fast() {
        let (mut v, mut lo, mut hi) = (0.5, 1.0f32, 0.0f32);
        for i in 0..200 { v = smooth(v, 0.5 + if i % 2 == 0 { 0.02 } else { -0.02 }, 0.004, 0.5); if i > 20 { lo = lo.min(v); hi = hi.max(v) } }
        assert!(hi - lo < 0.015, "{}", hi - lo);
        let mut f = 0.0; for _ in 0..10 { f = smooth(f, 1.0, 0.004, 0.5) } assert!(f > 0.9, "{f}");
        assert_eq!(boost(0.0), 1.0); assert_eq!(boost(9.0), 3.0);
    }
    #[test] fn dead_zone() { assert_eq!(curve(0.05, 0.05, 0.12, 1.8), (0.0, 0.0)); let (x, _) = curve(1.0, 0.0, 0.12, 1.8); assert!((x - 1.0).abs() < 1e-4) }
}
