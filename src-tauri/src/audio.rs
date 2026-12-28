//! Микшер: общая громкость, программы, устройства, микрофон
use serde_json::{json, Value};
use std::{collections::BTreeMap, ffi::c_void};
use windows::{core::*, Win32::{Devices::FunctionDiscovery::PKEY_Device_FriendlyName, Media::Audio::{Endpoints::*, *}, System::Com::{*}}};

// Официального способа сменить устройство по умолчанию у Windows нет; этим интерфейсом пользуется и сама панель звука.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    unsafe fn a1(&self) -> HRESULT; unsafe fn a2(&self) -> HRESULT; unsafe fn a3(&self) -> HRESULT; unsafe fn a4(&self) -> HRESULT; unsafe fn a5(&self) -> HRESULT;
    unsafe fn a6(&self) -> HRESULT; unsafe fn a7(&self) -> HRESULT; unsafe fn a8(&self) -> HRESULT; unsafe fn a9(&self) -> HRESULT; unsafe fn a10(&self) -> HRESULT;
    unsafe fn set_default(&self, id: PCWSTR, role: ERole) -> HRESULT;
}
const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

unsafe fn en() -> Result<IMMDeviceEnumerator> { unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) } }
unsafe fn vol(flow: EDataFlow) -> Result<IAudioEndpointVolume> { unsafe { en()?.GetDefaultAudioEndpoint(flow, eConsole)?.Activate(CLSCTX_ALL, None) } }
unsafe fn id_of(d: &IMMDevice) -> Result<String> { unsafe { let p = d.GetId()?; let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as *const c_void)); Ok(s) } }

unsafe fn sessions() -> Result<Vec<(String, String, ISimpleAudioVolume)>> {
    unsafe {
        let m: IAudioSessionManager2 = en()?.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
        let l = m.GetSessionEnumerator()?;
        let mut v = vec![];
        for i in 0..l.GetCount()? {
            let Ok(c) = l.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
            if c.GetState().is_ok_and(|s| s == AudioSessionStateExpired) { continue }
            let Ok(sv) = c.cast::<ISimpleAudioVolume>() else { continue };
            let pid = c.GetProcessId().unwrap_or(0);
            let (key, path) = if pid == 0 || c.IsSystemSoundsSession().0 == 0 { ("system".to_string(), String::new()) } else {
                let Some(p) = crate::sys::pid_path(pid) else { continue };
                (p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), p.to_string_lossy().into_owned())
            };
            v.push((key, path, sv));
        }
        Ok(v)
    }
}

pub fn state() -> Value {
    crate::sys::com(|| unsafe {
        let level = |f| vol(f).and_then(|v| Ok(json!({ "volume": (v.GetMasterVolumeLevelScalar()? * 100.0).round(), "muted": v.GetMute()?.as_bool() }))).unwrap_or(Value::Null);
        let mut apps: BTreeMap<String, Value> = BTreeMap::new();
        for (k, path, s) in sessions().unwrap_or_default() {
            let (v, m) = (s.GetMasterVolume().unwrap_or(1.0), s.GetMute().map(|b| b.as_bool()).unwrap_or(false));
            apps.entry(k.clone()).or_insert_with(|| json!({ "id": k, "path": path, "volume": (v * 100.0).round(), "muted": m }));
        }
        let outs = (|| -> Result<Vec<Value>> {
            let e = en()?;
            let cur = e.GetDefaultAudioEndpoint(eRender, eConsole).and_then(|d| id_of(&d)).unwrap_or_default();
            let c = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            let mut v = vec![];
            for i in 0..c.GetCount()? {
                let d = c.Item(i)?;
                let name = d.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(&PKEY_Device_FriendlyName)).map(|p| p.to_string()).unwrap_or_default();
                let id = id_of(&d)?;
                v.push(json!({ "name": name, "on": id == cur, "id": id }));
            }
            Ok(v)
        })().unwrap_or_default();
        json!({ "master": level(eRender), "mic": level(eCapture), "apps": apps.into_values().collect::<Vec<_>>(), "outs": outs })
    }).unwrap_or(Value::Null)
}

pub fn set(target: String, volume: Option<f32>, muted: Option<bool>) {
    crate::sys::com(move || unsafe {
        let nul = std::ptr::null();
        let v = volume.map(|v| (v / 100.0).clamp(0.0, 1.0));
        if target == "master" || target == "mic" {
            if let Ok(e) = vol(if target == "mic" { eCapture } else { eRender }) {
                if let Some(v) = v { let _ = e.SetMasterVolumeLevelScalar(v, nul); }
                if let Some(m) = muted { let _ = e.SetMute(m, nul); }
            }
            return;
        }
        for (k, _, s) in sessions().unwrap_or_default() {
            if k != target { continue }
            if let Some(v) = v { let _ = s.SetMasterVolume(v, nul); }
            if let Some(m) = muted { let _ = s.SetMute(m, nul); }
        }
    });
}

pub fn set_output(id: String) -> bool {
    crate::sys::com(move || unsafe {
        let w = crate::sys::wide(&id);
        let Ok(p) = CoCreateInstance::<_, IPolicyConfig>(&POLICY, None, CLSCTX_ALL) else { return false };
        [eConsole, eMultimedia, eCommunications].into_iter().all(|r| p.set_default(PCWSTR(w.as_ptr()), r).is_ok())
    }).unwrap_or(false)
}

/// Играет ли сейчас звук: тогда режим покоя не включается
pub fn playing() -> bool {
    crate::sys::com(|| unsafe {
        en().and_then(|e| e.GetDefaultAudioEndpoint(eRender, eConsole)).and_then(|d| d.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None)).and_then(|m| m.GetPeakValue()).is_ok_and(|p| p > 0.001)
    }).unwrap_or(false)
}
