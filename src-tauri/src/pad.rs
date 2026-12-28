//! Поток геймпада: читает все контроллеры через SDL3 и решает, кому сейчас идут нажатия
use crate::{config, input, sys};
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
enum Mode { Ui, Overlay, Web, Keyboard, Desktop, Off }
impl Mode { fn window(self) -> Option<&'static str> { match self { Mode::Ui => Some("main"), Mode::Overlay => Some("overlay"), Mode::Keyboard => Some("keyboard"), _ => None } } }

struct Pad { gp: *mut SDL_Gamepad, gyro: bool }

#[derive(Clone, Default, PartialEq)]
struct Frame { btn: [bool; 17], share: bool, lt: f32, rt: f32, ax: [f32; 4], gyro: [f32; 3] }

// Порядок кнопок как в стандартном Gamepad API: интерфейс и настройки используют те же номера
const ORDER: [SDL_GamepadButton; 17] = [
    SDL_GAMEPAD_BUTTON_SOUTH, SDL_GAMEPAD_BUTTON_EAST, SDL_GAMEPAD_BUTTON_WEST, SDL_GAMEPAD_BUTTON_NORTH, SDL_GAMEPAD_BUTTON_LEFT_SHOULDER, SDL_GAMEPAD_BUTTON_RIGHT_SHOULDER,
    SDL_GAMEPAD_BUTTON_INVALID, SDL_GAMEPAD_BUTTON_INVALID, SDL_GAMEPAD_BUTTON_BACK, SDL_GAMEPAD_BUTTON_START, SDL_GAMEPAD_BUTTON_LEFT_STICK, SDL_GAMEPAD_BUTTON_RIGHT_STICK,
    SDL_GAMEPAD_BUTTON_DPAD_UP, SDL_GAMEPAD_BUTTON_DPAD_DOWN, SDL_GAMEPAD_BUTTON_DPAD_LEFT, SDL_GAMEPAD_BUTTON_DPAD_RIGHT, SDL_GAMEPAD_BUTTON_GUIDE];

fn cstr(p: *const std::ffi::c_char) -> String { if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() } }

impl Pad {
    fn frame(&self) -> Frame {
        let mut f = Frame::default();
        unsafe {
            let a = |x| (SDL_GetGamepadAxis(self.gp, x) as f32 / 32767.0).clamp(-1.0, 1.0);
            for (i, b) in ORDER.iter().enumerate() { if *b != SDL_GAMEPAD_BUTTON_INVALID { f.btn[i] = SDL_GetGamepadButton(self.gp, *b) } }
            // «Поделиться» у Xbox Series и Switch. У DualSense на этом месте выключатель микрофона.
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
            json!({ "name": cstr(SDL_GetGamepadName(self.gp)), "layout": layout, "wireless": !wired, "percent": if pct >= 0 { Some(pct) } else { None },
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

fn game_running() -> bool { RUNS.lock().map(|r| r.iter().any(|r| r.seen)).unwrap_or(false) }

fn target(forced: bool, cache: &mut (isize, bool, bool)) -> Mode {
    if KEYBOARD.load(Relaxed) { return Mode::Keyboard }
    let h = sys::fg();
    if h != 0 && h == MAIN.load(Relaxed) { return Mode::Ui }
    // оверлей не забирает фокус, поэтому смотрим не на активное окно, а на то, открыт ли он
    if OVERLAY.load(Relaxed) != 0 { return if WEB.load(Relaxed) { Mode::Web } else { Mode::Overlay } }
    if forced { return Mode::Desktop }
    if cache.0 != h {
        let own = sys::pid_path(sys::hwnd_pid(h)).is_some_and(|p| runs().iter().any(|r| sys::inside(&p, &r.dir)));
        *cache = (h, own, false);
    }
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
    let (mut bias, mut calib): ([f32; 3], Option<(Instant, [f32; 3], u32)>) = ([0.0; 3], None);
    let (mut share_at, mut view_used) = (None::<Instant>, false);
    let (mut combo, mut combo_used) = (None::<Instant>, false);
    let mut low_warned: HashMap<u32, bool> = HashMap::new();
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
            let want = TEST.load(Relaxed) || config::on("gyroMouse") || config::on("gyroGames");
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
            let used = g.btn.iter().any(|b| *b) || g.ax.iter().any(|a| a.abs() > 0.5);
            if *id == active || (used && !f.btn.iter().any(|b| *b)) { if used { active = *id } f = g; }
        }
        if f.btn.iter().any(|b| *b) || f.ax.iter().any(|a| a.abs() > 0.35) { LAST_USE.store(clock(), Relaxed) }

        if let Some((t, sum, n)) = &mut calib {
            for i in 0..3 { sum[i] += f.gyro[i] } *n += 1;
            if t.elapsed() > Duration::from_millis(1500) { let k = *n as f32; bias = [sum[0] / k, sum[1] / k, sum[2] / k]; calib = None; let _ = app.emit_to("main", "calibrated", ()); }
        }
        for i in 0..3 { f.gyro[i] -= bias[i]; if f.gyro[i].abs() < 0.015 { f.gyro[i] = 0.0 } }

        // кому сейчас отдавать нажатия
        if modes.is_none_or(|t| t.elapsed() > Duration::from_millis(100)) {
            modes = Some(now);
            let m = target(forced, &mut cache);
            if m != mode {
                for h in &mut held { if let Some(a) = h.take() { input::hold(&a, false); } }
                next_rep = [None; 17];
                mode = m; armed = false; sent = Frame::default();
                if m != Mode::Desktop && m != Mode::Off { forced = false }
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
            if armed && f.btn[8] && matches!(mode, Mode::Off | Mode::Desktop) {
                if f.btn[3] && !prev.btn[3] { view_used = true; crate::shot_async(&app) }
                if f.btn[2] && !prev.btn[2] { view_used = true; crate::capture::toggle(&app) }
            }
        }
        if both { view_used = true }
        // два стика вместе: включить мышь там, где она отключена автоматически
        if armed && f.btn[10] && f.btn[11] && !(prev.btn[10] && prev.btn[11]) && matches!(mode, Mode::Off | Mode::Desktop) { forced = mode == Mode::Off; modes = None; unsafe { SDL_RumbleGamepad(open[&active].gp, 0x4000, 0x4000, 120); } }

        let idle_wait = match mode {
            Mode::Ui | Mode::Overlay | Mode::Keyboard => {
                let q = |v: f32| (v * 100.0).round() / 100.0;
                let mut s = f.clone();
                s.ax = s.ax.map(q); s.lt = q(s.lt); s.rt = q(s.rt); s.gyro = s.gyro.map(|v| (v * 1000.0).round() / 1000.0);
                if !TEST.load(Relaxed) { s.gyro = [0.0; 3] }
                if armed && s != sent && (s.btn != sent.btn || last_emit.elapsed() > Duration::from_millis(15)) {
                    let _ = app.emit_to(mode.window().unwrap_or("main"), "pad", json!({ "b": s.btn, "lt": s.lt, "rt": s.rt, "a": s.ax, "g": s.gyro }));
                    sent = s; last_emit = now;
                }
                8
            }
            // сайт в оверлее: курсор рисует и двигает сам JoyDock, мышь Windows и игра не участвуют
            Mode::Web if armed && !both => {
                let p = |i: usize| f.btn[i] && !prev.btn[i];
                let up = |i: usize| !f.btn[i] && prev.btn[i];
                let (x, y) = curve(f.ax[0], f.ax[1], 0.14, 1.7);
                let (sx, sy) = curve(f.ax[2], f.ax[3], 0.16, 1.5);
                let hat = |i: usize| f.btn[i] as i32 as f32;
                scroll_held = if sx != 0.0 || sy != 0.0 || f.btn[12] || f.btn[13] { scroll_held + dt } else { 0.0 };
                fx += x * 1100.0 * dt; fy += y * 1100.0 * dt;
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
                        else { input::tap(act); if input::repeats(act) { next_rep[i] = Some(now + Duration::from_millis(400)) } }
                    } else if !f.btn[i] {
                        if let Some(a) = held[i].take() { input::hold(&a, false); }
                        next_rep[i] = None;
                    } else if next_rep[i].is_some_and(|t| now >= t) { input::tap(act); next_rep[i] = Some(now + Duration::from_millis(45)) }
                }
                let dz = config::num("deadzone") / 100.0;
                let sm = config::num("smooth") / 100.0;
                for i in 0..4 { soft[i] = smooth(soft[i], f.ax[i], dt, sm) }
                let (x, y) = curve(soft[0], soft[1], dz, 1.0 + config::num("accel") / 50.0);
                let sp = 1500.0 * config::num("cursor") / 100.0 * if precise { 0.3 } else { 1.0 } * dt;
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
            Mode::Off if armed && config::on("gyroGames") && f.lt > 0.3 => { let (gx, gy) = gyro(&f, dt); fx += gx; fy += gy; flush(&mut fx, &mut fy); 4 }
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
    use super::{boost, curve, smooth};
    #[test] fn jitter_is_reduced_but_flicks_are_fast() {
        let (mut v, mut lo, mut hi) = (0.5, 1.0f32, 0.0f32);
        for i in 0..200 { v = smooth(v, 0.5 + if i % 2 == 0 { 0.02 } else { -0.02 }, 0.004, 0.5); if i > 20 { lo = lo.min(v); hi = hi.max(v) } }
        assert!(hi - lo < 0.015, "{}", hi - lo);
        let mut f = 0.0; for _ in 0..10 { f = smooth(f, 1.0, 0.004, 0.5) } assert!(f > 0.9, "{f}");
        assert_eq!(boost(0.0), 1.0); assert_eq!(boost(9.0), 3.0);
    }
    #[test] fn dead_zone() { assert_eq!(curve(0.05, 0.05, 0.12, 1.8), (0.0, 0.0)); let (x, _) = curve(1.0, 0.0, 0.12, 1.8); assert!((x - 1.0).abs() < 1e-4) }
}
