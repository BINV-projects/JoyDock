//! Скриншоты и запись видео. Кадры берёт Windows.Graphics.Capture (как Xbox Game Bar), запасной путь: GDI.
//! Видео кодирует Media Foundation: H.264 и AAC, по возможности на видеокарте.
use crate::{config, hud, pad, sys};
use serde_json::{json, Value};
use std::{collections::VecDeque, ffi::c_void, fs, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex}, time::{Duration, Instant, SystemTime}};
use tauri::{AppHandle, Emitter};
use windows::{core::*, Graphics::{Capture::*, DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat}}, Win32::{Foundation::*,
    Graphics::{Direct3D::D3D_DRIVER_TYPE_HARDWARE, Direct3D11::*, Dxgi::{Common::DXGI_SAMPLE_DESC, IDXGIDevice}, Gdi::*},
    Media::{timeBeginPeriod, timeEndPeriod, Audio::*, MediaFoundation::*}, Storage::FileSystem::GetDiskFreeSpaceExW,
    System::{Com::*, LibraryLoader::{GetProcAddress, LoadLibraryW}, WinRT::{Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess}, Graphics::Capture::IGraphicsCaptureItemInterop}},
    UI::Shell::*}};

struct Rec { stop: Arc<AtomicBool>, done: Arc<AtomicBool>, at: Instant }
static REC: Mutex<Option<Rec>> = Mutex::new(None);

/// Папка по умолчанию: «Изображения» или «Видео», внутри JoyDock
fn standard(video: bool) -> PathBuf {
    let id = if video { &FOLDERID_Videos } else { &FOLDERID_Pictures };
    let base = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok().map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as *const c_void)); s }) };
    base.map(PathBuf::from).unwrap_or_else(config::dir).join("JoyDock")
}
/// Куда сохранять сейчас. Если выбранная папка пропала (вынули флешку), снимок не теряется, а идёт в обычную.
pub fn folder(video: bool) -> PathBuf {
    let own = config::get(if video { "videoDir" } else { "shotDir" }).as_str().map(PathBuf::from).filter(|p| p.is_absolute());
    if let Some(p) = own { if fs::create_dir_all(&p).is_ok() { return p } }
    let d = standard(video);
    let _ = fs::create_dir_all(&d);
    d
}
pub fn writable(dir: &str) -> bool {
    let p = Path::new(dir).join(".joydock-test");
    Path::new(dir).is_absolute() && fs::write(&p, b"").is_ok() && fs::remove_file(&p).is_ok()
}

/// Имя по игре или окну, которое сейчас снимают
fn new_file(video: bool) -> PathBuf {
    let h = pad::subject();
    let game = sys::pid_path(sys::hwnd_pid(h)).and_then(|p| pad::runs().into_iter().find(|r| sys::inside(&p, &r.dir)).map(|r| r.name).or_else(|| p.file_stem().map(|s| s.to_string_lossy().into_owned())));
    let n = match game { Some(n) if !n.eq_ignore_ascii_case("explorer") => n, _ => crate::i18n::tr("Рабочий стол") };
    let n: String = n.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { ' ' } else { c }).take(80).collect();
    let n = n.trim().trim_end_matches('.').to_string();
    let mut d = folder(video);
    if config::on("dirByGame") { let g = d.join(&n); if fs::create_dir_all(&g).is_ok() { d = g } }
    d.join(format!("{n} {}.{}", sys::stamp(), if video { "mp4" } else { "png" }))
}
/// Наши файлы узнаём по дате в конце имени: в выбранной папке может лежать и чужое
fn our_name(p: &Path, video: bool) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case(if video { "mp4" } else { "png" })) && p.file_stem().is_some_and(|s| {
        let c: Vec<char> = s.to_string_lossy().chars().collect();
        c.len() > 20 && c[c.len() - 20..].iter().zip(" 0000-00-00 00-00-00".chars()).all(|(a, b)| if b == '0' { a.is_ascii_digit() } else { *a == b })
    })
}
fn roots(video: bool) -> Vec<PathBuf> { let (a, b) = (folder(video), standard(video)); if a == b { vec![a] } else { vec![a, b] } }

// ---------- источник кадров ----------
struct Wgc { ctx: ID3D11DeviceContext, dev: ID3D11Device, d3d: IDirect3DDevice, pool: Direct3D11CaptureFramePool, session: GraphicsCaptureSession, size: windows::Graphics::SizeInt32, staging: Option<(ID3D11Texture2D, u32, u32)> }
struct Gdi { dc: HDC, bmp: HBITMAP, bits: *mut u8, r: RECT }
enum Grab { Wgc(Wgc), Gdi(Gdi) }

impl Wgc {
    fn new(m: HMONITOR) -> Result<Self> {
        unsafe {
            if !GraphicsCaptureSession::IsSupported()? { return Err(E_FAIL.into()) }
            let item: GraphicsCaptureItem = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForMonitor(m)?;
            let (mut dev, mut ctx) = (None, None);
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))?;
            let (dev, ctx) = (dev.ok_or(E_FAIL)?, ctx.ok_or(E_FAIL)?);
            let d3d: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dev.cast::<IDXGIDevice>()?)?.cast()?;
            let size = item.Size()?;
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&d3d, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size)?;
            let session = pool.CreateCaptureSession(&item)?;
            let _ = session.SetIsCursorCaptureEnabled(false);
            let _ = session.SetIsBorderRequired(false); // жёлтую рамку можно убрать только в Windows 11
            session.StartCapture()?;
            Ok(Self { ctx, dev, d3d, pool, session, size, staging: None })
        }
    }
    fn frame(&mut self, f: &mut dyn FnMut(&[u8], usize, usize, usize)) -> Result<bool> {
        unsafe {
            let mut last = None;
            while let Ok(n) = self.pool.TryGetNextFrame() { last = Some(n) }
            let Some(fr) = last else { return Ok(false) };
            let tex: ID3D11Texture2D = fr.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
            let mut d = D3D11_TEXTURE2D_DESC::default();
            tex.GetDesc(&mut d);
            if self.staging.as_ref().is_none_or(|s| (s.1, s.2) != (d.Width, d.Height)) {
                let sd = D3D11_TEXTURE2D_DESC { Width: d.Width, Height: d.Height, MipLevels: 1, ArraySize: 1, Format: d.Format, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: 0 };
                let mut t = None;
                self.dev.CreateTexture2D(&sd, None, Some(&mut t))?;
                self.staging = Some((t.ok_or(E_FAIL)?, d.Width, d.Height));
            }
            let Some((st, w, h)) = &self.staging else { return Ok(false) };
            self.ctx.CopyResource(st, &tex);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(st, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let (w, h, p) = (*w as usize, *h as usize, m.RowPitch as usize);
            f(std::slice::from_raw_parts(m.pData as *const u8, p * (h - 1) + w * 4), p, w, h);
            self.ctx.Unmap(st, 0);
            // игра сменила разрешение
            let now = fr.ContentSize()?;
            if now != self.size && now.Width > 0 && now.Height > 0 { self.size = now; self.pool.Recreate(&self.d3d, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, now)? }
            Ok(true)
        }
    }
}
impl Drop for Wgc { fn drop(&mut self) { let _ = self.session.Close(); let _ = self.pool.Close(); } }

impl Gdi {
    fn new(m: HMONITOR) -> Result<Self> {
        unsafe {
            let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            GetMonitorInfoW(m, &mut mi).ok()?;
            let r = mi.rcMonitor;
            let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: r.right - r.left, biHeight: r.top - r.bottom, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
            let (dc, mut bits) = (CreateCompatibleDC(None), std::ptr::null_mut());
            let bmp = CreateDIBSection(None, &bi, DIB_RGB_COLORS, &mut bits, None, 0)?;
            SelectObject(dc, bmp.into());
            Ok(Self { dc, bmp, bits: bits as *mut u8, r })
        }
    }
    fn frame(&mut self, f: &mut dyn FnMut(&[u8], usize, usize, usize)) -> Result<bool> {
        unsafe {
            let (w, h) = (self.r.right - self.r.left, self.r.bottom - self.r.top);
            let s = GetDC(None);
            let ok = BitBlt(self.dc, 0, 0, w, h, Some(s), self.r.left, self.r.top, SRCCOPY);
            ReleaseDC(None, s);
            ok?;
            let _ = GdiFlush();
            let (w, h) = (w as usize, h as usize);
            f(std::slice::from_raw_parts(self.bits, w * h * 4), w * 4, w, h);
            Ok(true)
        }
    }
}
impl Drop for Gdi { fn drop(&mut self) { unsafe { let _ = DeleteDC(self.dc); let _ = DeleteObject(self.bmp.into()); } } }

impl Grab {
    /// Первый кадр обязателен: если новый способ молчит, сразу переходим на запасной
    fn open(f: &mut dyn FnMut(&[u8], usize, usize, usize)) -> Result<Self> {
        let m = sys::monitor_of(pad::subject());
        if let Ok(mut g) = Wgc::new(m) {
            let t = Instant::now();
            while t.elapsed() < Duration::from_millis(1200) { if g.frame(f).unwrap_or(false) { return Ok(Self::Wgc(g)) } std::thread::sleep(Duration::from_millis(8)); }
        }
        let mut g = Gdi::new(m)?;
        g.frame(f)?;
        Ok(Self::Gdi(g))
    }
    fn frame(&mut self, f: &mut dyn FnMut(&[u8], usize, usize, usize)) -> Result<bool> { match self { Self::Wgc(g) => g.frame(f), Self::Gdi(g) => g.frame(f) } }
}

fn mta<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    std::thread::spawn(move || unsafe { let ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok(); let r = f(); if ok { CoUninitialize() } r }).join().ok()
}

// ---------- скриншот ----------
pub fn shot(app: &AppHandle) -> std::result::Result<String, String> {
    let r: std::result::Result<String, String> = mta(snap).unwrap_or_else(|| Err("Не удалось снять экран".into()));
    match &r { Ok(p) => { hud::toast("Скриншот сохранён"); let _ = app.emit("shot", p); } Err(e) => hud::toast(e) }
    r
}
fn snap() -> std::result::Result<String, String> {
        let mut px = (vec![], 0u32, 0u32);
        Grab::open(&mut |s, stride, w, h| {
            let mut v = Vec::with_capacity(w * h * 3);
            for y in 0..h { for p in s[y * stride..y * stride + w * 4].chunks_exact(4) { v.extend_from_slice(&[p[2], p[1], p[0]]) } }
            px = (v, w as u32, h as u32);
        }).map_err(|e| format!("Не удалось снять экран: {}", e.message()))?;
        let file = new_file(false);
        (|| -> std::result::Result<(), Box<dyn std::error::Error>> {
            let mut e = png::Encoder::new(std::io::BufWriter::new(fs::File::create(&file)?), px.1, px.2);
            e.set_color(png::ColorType::Rgb);
            e.set_depth(png::BitDepth::Eight);
            e.set_compression(png::Compression::Fast);
            e.set_filter(png::FilterType::Sub);
            e.write_header()?.write_image_data(&px.0)?;
            Ok(())
        })().map_err(|e| format!("Не удалось сохранить скриншот: {e}"))?;
        Ok(file.to_string_lossy().into_owned())
}

/// JoyDock.exe --capturetest файл.json: пробный скриншот и 4 секунды записи, чтобы понять, что работает на этом компьютере
pub fn test() -> Value {
    std::thread::spawn(|| hud::run(None));
    let how = mta(|| Grab::open(&mut |_, _, _, _| {}).map(|g| match g { Grab::Wgc(_) => "Windows.Graphics.Capture", Grab::Gdi(_) => "GDI" }).map_err(|e| e.message()));
    let shot = mta(snap);
    let file = new_file(true);
    let f = file.clone();
    let rec = mta(move || { let s = Arc::new(AtomicBool::new(false)); let t = s.clone(); std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(5)); t.store(true, Relaxed) }); record(&f, &s) });
    json!({ "source": format!("{how:?}"), "shot": format!("{shot:?}"), "record": format!("{rec:?}"), "file": file, "bytes": fs::metadata(&file).map(|m| m.len()).unwrap_or(0), "sound": mta(|| Sound::open(false).map(|_| "ok").map_err(|e| e.message())).map(|r| format!("{r:?}")) })
}

// ---------- запись ----------
pub fn seconds() -> Option<u64> { REC.lock().ok()?.as_ref().filter(|r| !r.done.load(Relaxed)).map(|r| r.at.elapsed().as_secs()) }

pub fn toggle(app: &AppHandle) {
    if stop(false) { return }
    let (stop, done) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    if let Ok(mut r) = REC.lock() { *r = Some(Rec { stop: stop.clone(), done: done.clone(), at: Instant::now() }) }
    let app = app.clone();
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); timeBeginPeriod(1); }
        let file = new_file(true);
        let _ = app.emit("rec", json!({ "on": true }));
        let r = record(&file, &stop);
        unsafe { timeEndPeriod(1); }
        done.store(true, Relaxed);
        let msg = match &r { Ok(()) => "Видео сохранено".to_string(), Err(e) => { let _ = fs::remove_file(&file); format!("Запись не получилась: {e}") } };
        hud::toast(&msg);
        let _ = app.emit("rec", json!({ "on": false, "file": r.is_ok().then(|| file.to_string_lossy().into_owned()), "text": msg }));
    });
}

/// Останавливает запись. С wait ждёт, пока файл допишется: без этого mp4 не откроется.
pub fn stop(wait: bool) -> bool {
    let Some((s, d)) = REC.lock().ok().and_then(|r| r.as_ref().map(|r| (r.stop.clone(), r.done.clone()))) else { return false };
    if d.load(Relaxed) { return false }
    s.store(true, Relaxed);
    let t = Instant::now();
    while wait && !d.load(Relaxed) && t.elapsed() < Duration::from_secs(15) { std::thread::sleep(Duration::from_millis(30)) }
    true
}

/// Media Foundation подключается на ходу: в выпусках Windows N её может не быть, и сама программа всё равно должна открываться
struct Mf { plat: HMODULE, rw: HMODULE }
impl Mf {
    fn load() -> Result<Self> {
        unsafe {
            let m = Self { plat: LoadLibraryW(w!("mfplat.dll"))?, rw: LoadLibraryW(w!("mfreadwrite.dll"))? };
            let f: unsafe extern "system" fn(u32, u32) -> HRESULT = std::mem::transmute(GetProcAddress(m.plat, s!("MFStartup")).ok_or(E_FAIL)?);
            f(0x0002_0070, 0).ok()?;
            Ok(m)
        }
    }
    unsafe fn make<T: Interface>(&self, name: PCSTR, arg: Option<u32>, after: bool) -> Result<T> {
        unsafe {
            let p = GetProcAddress(self.plat, name).ok_or(E_FAIL)?;
            let mut o: *mut c_void = std::ptr::null_mut();
            match arg {
                None => std::mem::transmute::<_, unsafe extern "system" fn(*mut *mut c_void) -> HRESULT>(p)(&mut o).ok()?,
                Some(n) if after => std::mem::transmute::<_, unsafe extern "system" fn(*mut *mut c_void, u32) -> HRESULT>(p)(&mut o, n).ok()?,
                Some(n) => std::mem::transmute::<_, unsafe extern "system" fn(u32, *mut *mut c_void) -> HRESULT>(p)(n, &mut o).ok()?,
            }
            Ok(T::from_raw(o))
        }
    }
    fn media_type(&self) -> Result<IMFMediaType> { unsafe { self.make(s!("MFCreateMediaType"), None, false) } }
    fn sample(&self, data: &[u8], at: i64, dur: i64) -> Result<IMFSample> {
        unsafe {
            let b: IMFMediaBuffer = self.make(s!("MFCreateMemoryBuffer"), Some(data.len() as u32), false)?;
            let mut p = std::ptr::null_mut();
            b.Lock(&mut p, None, None)?;
            std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
            b.Unlock()?;
            b.SetCurrentLength(data.len() as u32)?;
            let s: IMFSample = self.make(s!("MFCreateSample"), None, false)?;
            s.AddBuffer(&b)?;
            s.SetSampleTime(at)?;
            s.SetSampleDuration(dur)?;
            Ok(s)
        }
    }
    fn writer(&self, file: &Path, hw: bool) -> Result<IMFSinkWriter> {
        unsafe {
            let a: IMFAttributes = self.make(s!("MFCreateAttributes"), Some(2), true)?;
            a.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, hw as u32)?;
            a.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
            let f: unsafe extern "system" fn(PCWSTR, *mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT = std::mem::transmute(GetProcAddress(self.rw, s!("MFCreateSinkWriterFromURL")).ok_or(E_FAIL)?);
            let (n, mut o) = (sys::wide(&file.to_string_lossy()), std::ptr::null_mut());
            f(PCWSTR(n.as_ptr()), std::ptr::null_mut(), a.as_raw(), &mut o).ok()?;
            Ok(IMFSinkWriter::from_raw(o))
        }
    }
}

const RATE: usize = 48000;
/// Один источник звука: то, что слышно в колонках, или микрофон
struct Sound { client: IAudioClient, cap: IAudioCaptureClient, q: VecDeque<i16> }
impl Sound {
    fn open(mic: bool) -> Result<Self> {
        unsafe {
            let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let client: IAudioClient = e.GetDefaultAudioEndpoint(if mic { eCapture } else { eRender }, eConsole)?.Activate(CLSCTX_ALL, None)?;
            let wf = WAVEFORMATEX { wFormatTag: 1, nChannels: 2, nSamplesPerSec: RATE as u32, nAvgBytesPerSec: RATE as u32 * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY | if mic { 0 } else { AUDCLNT_STREAMFLAGS_LOOPBACK }, 10_000_000, 0, &wf, None)?;
            let cap = client.GetService()?;
            client.Start()?;
            Ok(Self { client, cap, q: VecDeque::new() })
        }
    }
    /// Забирает накопившееся. Пока ничего не играет, Windows не присылает даже тишину, поэтому паузу дополняем сами.
    fn pull(&mut self, written: usize, now: usize) {
        unsafe {
            while self.cap.GetNextPacketSize().is_ok_and(|n| n > 0) {
                let (mut p, mut n, mut fl) = (std::ptr::null_mut(), 0u32, 0u32);
                if self.cap.GetBuffer(&mut p, &mut n, &mut fl, None, None).is_err() { return }
                let n = n as usize;
                align(&mut self.q, written, now, n);
                if fl & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null() { self.q.extend(std::iter::repeat_n(0i16, n * 2)) } else { self.q.extend(std::slice::from_raw_parts(p as *const i16, n * 2)) }
                let _ = self.cap.ReleaseBuffer(n as u32);
            }
        }
    }
}
impl Drop for Sound { fn drop(&mut self) { unsafe { let _ = self.client.Stop(); } } }

/// Новый звук после паузы встаёт на своё место во времени, а не вплотную к старому
fn align(q: &mut VecDeque<i16>, written: usize, now: usize, n: usize) {
    let (have, want) = (written + q.len() / 2 + n, now);
    if have + RATE / 20 < want { q.extend(std::iter::repeat_n(0i16, (want - have) * 2)) }
}
fn mix(list: &mut [Sound], frames: usize) -> Vec<u8> {
    let mut o = vec![0i16; frames * 2];
    for s in list { let n = s.q.len().min(o.len()); for (a, b) in o.iter_mut().zip(s.q.drain(..n)) { *a = a.saturating_add(b) } }
    o.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn record(file: &Path, stop: &AtomicBool) -> std::result::Result<(), String> {
    let mf = Mf::load().map_err(|_| "в этой версии Windows нет компонентов мультимедиа. Установите Media Feature Pack")?;
    let fps = if config::num("recFps") >= 45.0 { 60u32 } else { 30 };
    let mut nv: Vec<u8> = vec![];
    let mut size = (0usize, 0usize);
    let mut conv = |s: &[u8], stride: usize, w: usize, h: usize| {
        if size.0 == 0 { size = pixels::fit(w, h, 1440); nv = vec![0; size.0 * size.1 * 3 / 2] }
        pixels::nv12(s, stride, w, h, &mut nv, size.0, size.1);
    };
    let mut grab = Grab::open(&mut conv).map_err(|e| e.message())?;
    let (w, h) = size;
    let mut sounds: Vec<Sound> = vec![];
    if config::on("recAudio") { sounds.extend(Sound::open(false).ok()) }
    if config::on("recMic") { sounds.extend(Sound::open(true).ok()) }
    // видеокарта иногда отказывает (занята или нет кодировщика): тогда кодируем процессором
    let (wr, vs, au) = match open_writer(&mf, file, true, w, h, fps, !sounds.is_empty()) { Ok(x) => x, Err(first) => open_writer(&mf, file, false, w, h, fps, !sounds.is_empty()).map_err(|e| format!("кодировщик видео не запустился ({}, {})", first.code(), e.code()))? };
    hud::toast("Запись началась");
    let (start, mut idx, mut written) = (Instant::now(), 0u64, 0usize);
    let tick = |i: u64| Duration::from_nanos(i * 1_000_000_000 / fps as u64);
    let run = (|| -> Result<Option<String>> {
        while !stop.load(Relaxed) {
            let due = tick(idx);
            if let Some(d) = due.checked_sub(start.elapsed()) { std::thread::sleep(d) }
            // не успеваем: пропускаем кадры, а не копим отставание
            let late = (start.elapsed().as_nanos() * fps as u128 / 1_000_000_000) as u64;
            if late > idx + 1 { idx = late }
            let _ = grab.frame(&mut |s, st, a, b| pixels::nv12(s, st, a, b, &mut nv, w, h));
            unsafe { wr.WriteSample(vs, &mf.sample(&nv, (tick(idx).as_nanos() / 100) as i64, 10_000_000 / fps as i64)?)?; }
            if let Some(a) = au {
                let now = (start.elapsed().as_secs_f64() * RATE as f64) as usize;
                for s in &mut sounds { s.pull(written, now) }
                let n = now.saturating_sub(RATE / 10).saturating_sub(written);
                if n >= RATE / 50 { unsafe { wr.WriteSample(a, &mf.sample(&mix(&mut sounds, n), (written as u64 * 10_000_000 / RATE as u64) as i64, (n as u64 * 10_000_000 / RATE as u64) as i64)?)?; } written += n; }
            }
            idx += 1;
            if idx % (fps as u64 * 5) == 0 && free_mb(file) < 500 { return Ok(Some("Место на диске заканчивается, запись остановлена".into())) }
        }
        Ok(None)
    })();
    let end = unsafe { wr.Finalize() };
    match run { Err(e) => return Err(format!("запись прервалась ({})", e.code())), Ok(Some(m)) => hud::toast(&m), _ => {} }
    end.map_err(|e| format!("файл не дописан ({})", e.code()))
}

fn free_mb(f: &Path) -> u64 {
    let (p, mut n) = (sys::wide(&f.parent().unwrap_or(f).to_string_lossy()), 0u64);
    unsafe { if GetDiskFreeSpaceExW(PCWSTR(p.as_ptr()), Some(&mut n), None, None).is_ok() { n >> 20 } else { u64::MAX } }
}

fn open_writer(mf: &Mf, file: &Path, hw: bool, w: usize, h: usize, fps: u32, audio: bool) -> Result<(IMFSinkWriter, u32, Option<u32>)> {
    unsafe {
        let two = |a: u64, b: u64| a << 32 | b;
        let k = match config::get("recQuality").as_str() { Some("low") => 0.06, Some("high") => 0.17, _ => 0.1 };
        let wr = mf.writer(file, hw)?;
        let video = |t: &GUID| -> Result<IMFMediaType> {
            let m = mf.media_type()?;
            m.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            m.SetGUID(&MF_MT_SUBTYPE, t)?;
            m.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            m.SetUINT64(&MF_MT_FRAME_SIZE, two(w as u64, h as u64))?;
            m.SetUINT64(&MF_MT_FRAME_RATE, two(fps as u64, 1))?;
            m.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, two(1, 1))?;
            m.SetUINT32(&MF_MT_YUV_MATRIX, 1)?; // BT.709
            m.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, 2)?; // 16–235
            Ok(m)
        };
        let out = video(&MFVideoFormat_H264)?;
        out.SetUINT32(&MF_MT_AVG_BITRATE, ((w * h) as f64 * fps as f64 * k).clamp(2e6, 60e6) as u32)?;
        out.SetUINT32(&MF_MT_MPEG2_PROFILE, 100)?;
        let vs = wr.AddStream(&out)?;
        let inp = video(&MFVideoFormat_NV12)?;
        inp.SetUINT32(&MF_MT_DEFAULT_STRIDE, w as u32)?;
        wr.SetInputMediaType(vs, &inp, None)?;
        let mut au = None;
        if audio {
            let sound = |t: &GUID, bps: u32| -> Result<IMFMediaType> {
                let m = mf.media_type()?;
                m.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
                m.SetGUID(&MF_MT_SUBTYPE, t)?;
                m.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
                m.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE as u32)?;
                m.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
                m.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bps)?;
                Ok(m)
            };
            let a = wr.AddStream(&sound(&MFAudioFormat_AAC, 24000)?)?;
            let pcm = sound(&MFAudioFormat_PCM, RATE as u32 * 4)?;
            pcm.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
            pcm.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?;
            wr.SetInputMediaType(a, &pcm, None)?;
            au = Some(a);
        }
        wr.BeginWriting()?;
        Ok((wr, vs, au))
    }
}

// ---------- галерея ----------
pub fn list() -> Vec<Value> {
    let mut v: Vec<Value> = vec![];
    for video in [false, true] {
        for root in roots(video) {
            let mut dirs = vec![root.clone()];
            dirs.extend(fs::read_dir(&root).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.is_dir()).take(300));
            for f in dirs.iter().flat_map(|d| fs::read_dir(d).into_iter().flatten().flatten()) {
                let p = f.path();
                if !our_name(&p, video) || v.iter().any(|x| x["path"] == json!(p)) { continue }
                let Ok(m) = f.metadata() else { continue };
                let at = m.modified().ok().and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
                v.push(json!({ "path": p, "name": p.file_stem().map(|s| s.to_string_lossy().into_owned()), "video": video, "at": at, "size": m.len() }));
            }
        }
    }
    v.sort_by_key(|x| std::cmp::Reverse(x["at"].as_u64()));
    v
}
pub fn ours(p: &Path) -> bool { p.is_file() && !p.components().any(|c| c.as_os_str() == "..") && [false, true].into_iter().any(|v| our_name(p, v) && roots(v).iter().any(|r| sys::inside(p, r))) }
/// В корзину, а не насовсем
pub fn recycle(p: &Path) -> bool {
    if !ours(p) { return false }
    let mut f = sys::wide(&p.to_string_lossy());
    f.push(0);
    sys::com(move || unsafe {
        let mut o = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(f.as_ptr()), fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16, ..Default::default() };
        SHFileOperationW(&mut o) == 0
    }).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn only_our_files() {
        assert!(our_name(Path::new("Игра 2 2026-12-28 07-03-07.png"), false));
        assert!(!our_name(Path::new("Паспорт.png"), false) && !our_name(Path::new("Игра 2026-12-28 07-03-07.png"), true) && !our_name(Path::new("2026-12-28.png"), false));
    }
    #[test] fn sound_after_pause_lands_in_place() {
        let mut q = VecDeque::new();
        align(&mut q, 0, 96000, 480); // две секунды тишины, затем пакет 10 мс
        assert_eq!(q.len() / 2 + 480, 96000);
        let mut q = VecDeque::from(vec![1i16; 9600]);
        align(&mut q, 0, 5300, 480); // небольшое дрожание времени не трогаем
        assert_eq!(q.len(), 9600);
    }
}
