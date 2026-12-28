//! Свой плеер для папки «Музыка». Играет в самой программе, поэтому не замолкает, когда оверлей закрыт.
use crate::config;
use serde_json::{json, Value};
use std::{path::{Path, PathBuf}, sync::Mutex};
use windows::{core::*, Media::{Core::MediaSource, MediaPlaybackType, Playback::*}, Storage::StorageFile, Win32::{System::Com::*, UI::Shell::*}};

struct Mine { player: MediaPlayer, list: MediaPlaybackList, names: Vec<(String, String)> }
static PLAYER: Mutex<Option<Mine>> = Mutex::new(None);

/// Выбранная папка или системная «Музыка»
pub fn folder() -> Option<PathBuf> {
    if let Some(p) = config::get("musicDir").as_str().map(PathBuf::from).filter(|p| p.is_dir()) { return Some(p) }
    unsafe { let p = SHGetKnownFolderPath(&FOLDERID_Music, KF_FLAG_DEFAULT, None).ok()?; let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as *const _)); s.map(PathBuf::from) }
}

pub fn list() -> Vec<Value> {
    fn walk(d: &Path, deep: u8, skip: &[PathBuf], out: &mut Vec<Value>) {
        for f in std::fs::read_dir(d).into_iter().flatten().flatten() {
            if out.len() >= 1000 { return }
            let p = f.path();
            if p.is_dir() { if deep < 4 && !skip.contains(&p) { walk(&p, deep + 1, skip, out) } continue }
            if !p.extension().is_some_and(|e| ["mp3", "flac", "m4a", "wav", "wma", "aac", "ogg", "opus"].iter().any(|x| e.eq_ignore_ascii_case(x))) { continue }
            out.push(json!({ "path": p, "name": p.file_stem().map(|s| s.to_string_lossy().into_owned()), "folder": if deep > 0 { d.file_name().map(|s| s.to_string_lossy().into_owned()) } else { None } }));
        }
    }
    let mut v = vec![];
    // папки со своими записями пропускаем
    if let Some(r) = folder() { walk(&r, 0, &[crate::capture::folder(true), crate::capture::folder(false)], &mut v) }
    v.sort_by_key(|x| (x["folder"].as_str().unwrap_or("").to_lowercase(), x["name"].as_str().unwrap_or("").to_lowercase()));
    v
}

/// Играет выбранную песню, а за ней остальные по порядку
pub fn play(first: String) -> std::result::Result<(), String> {
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let all: Vec<(String, String)> = list().iter().filter_map(|x| Some((x["path"].as_str()?.to_string(), x["name"].as_str()?.to_string()))).collect();
        let at = all.iter().position(|x| x.0 == first).ok_or("Песня не найдена")?;
        let run = || -> Result<()> {
            let q = MediaPlaybackList::new()?;
            let mut names = vec![];
            for (path, name) in all.iter().cycle().skip(at).take(all.len().min(100)) {
                let Ok(f) = StorageFile::GetFileFromPathAsync(&HSTRING::from(path)).and_then(|f| f.get()) else { continue };
                let item = MediaPlaybackItem::Create(&MediaSource::CreateFromStorageFile(&f)?)?;
                let d = item.GetDisplayProperties()?;
                d.SetType(MediaPlaybackType::Music)?;
                d.MusicProperties()?.SetTitle(&HSTRING::from(name))?;
                item.ApplyDisplayProperties(&d)?;
                q.Items()?.Append(&item)?;
                names.push((name.clone(), Path::new(path).parent().and_then(|d| d.file_name()).map(|d| d.to_string_lossy().into_owned()).unwrap_or_default()));
            }
            let mut g = PLAYER.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(old) = g.take() { let _ = old.player.Pause(); let _ = old.player.Close(); }
            let p = MediaPlayer::new()?;
            p.SetVolume(config::num("musicVol") as f64 / 100.0)?;
            p.SetSource(&q)?;
            p.Play()?;
            *g = Some(Mine { player: p, list: q, names });
            Ok(())
        };
        run().map_err(|e| format!("Не удалось включить музыку: {}", e.message()))
    }).join().unwrap_or_else(|_| Err("Не удалось включить музыку".into()))
}
fn with<T>(f: impl FnOnce(&Mine) -> Result<T>) -> Option<T> { PLAYER.lock().ok().and_then(|g| g.as_ref().and_then(|m| f(m).ok())) }
fn playing(m: &Mine) -> bool { m.player.PlaybackSession().and_then(|s| s.PlaybackState()).is_ok_and(|s| s == MediaPlaybackState::Playing || s == MediaPlaybackState::Opening || s == MediaPlaybackState::Buffering) }
pub fn now() -> Value {
    with(|m| {
        let i = m.list.CurrentItemIndex().unwrap_or(0) as usize;
        let (t, a) = m.names.get(i).or(m.names.first()).cloned().unwrap_or_default();
        Ok(json!({ "title": t, "artist": a, "playing": playing(m), "key": format!("own|{t}"), "cover": null, "own": true }))
    }).unwrap_or(Value::Null)
}
pub fn control(k: &str) { with(|m| match k { "medianext" => m.list.MoveNext().map(|_| ()), "mediaprev" => m.list.MovePrevious().map(|_| ()), _ if playing(m) => m.player.Pause(), _ => m.player.Play() }); }
pub fn pause() { with(|m| m.player.Pause()); }
pub fn stop() { if let Some(m) = PLAYER.lock().ok().and_then(|mut g| g.take()) { let _ = m.player.Pause(); let _ = m.player.Close(); } }
pub fn volume() { with(|m| m.player.SetVolume(config::num("musicVol") as f64 / 100.0)); }
