use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub volume: f32,
    pub muted: bool,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppAudioSession {
    pub key: String,
    pub name: String,
    pub process_name: String,
    pub pid: u32,
    pub volume: f32,
    pub muted: bool,
    pub peak: f32,
    pub active: bool,
    pub is_system: bool,
    pub icon_data_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioState {
    pub default_device_id: String,
    pub default_device_name: String,
    pub default_device_kind: String,
    pub master_volume: f32,
    pub master_muted: bool,
    pub master_peak: f32,
    pub devices: Vec<PlaybackDevice>,
    pub sessions: Vec<AppAudioSession>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveMeters {
    pub master_volume: f32,
    pub master_muted: bool,
    pub master_peak: f32,
    pub sessions: Vec<SessionMeter>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionMeter {
    pub key: String,
    pub volume: f32,
    pub muted: bool,
    pub peak: f32,
    pub active: bool,
}

pub fn infer_device_kind(name: &str) -> String {
    let lower = name.to_lowercase();
    if lower.contains("headphone")
        || lower.contains("headset")
        || lower.contains("ear")
        || lower.contains("buds")
        || lower.contains("airpods")
        || lower.contains("iem")
        || lower.contains("ja11")
    {
        "headphones".to_string()
    } else if lower.contains("hdmi")
        || lower.contains("display")
        || lower.contains("monitor")
        || lower.contains("nvidia")
        || lower.contains("amd")
    {
        "monitor".to_string()
    } else if lower.contains("bluetooth") || lower.contains("bt ") {
        "bluetooth".to_string()
    } else {
        "speaker".to_string()
    }
}

#[cfg(windows)]
mod win_impl {
    use super::*;
    use std::collections::HashMap;
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows::core::{GUID, HRESULT, Interface, PCWSTR, PWSTR};
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Foundation::{CloseHandle, MAX_PATH};
    use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
    use windows::Win32::Media::Audio::{
        eCommunications, eConsole, eMultimedia, eRender, AudioSessionStateActive,
        AudioSessionStateExpired, IAudioSessionControl2, IAudioSessionEnumerator,
        IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume,
        MMDeviceEnumerator, DEVICE_STATE_ACTIVE, ERole,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED,
        STGM_READ,
    };
    use base64::Engine;
    use std::sync::{Mutex, OnceLock};
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };
    use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

    const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const IID_POLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

    #[repr(C)]
    struct IPolicyConfigVtbl {
        query_interface: usize,
        add_ref: usize,
        release: unsafe extern "system" fn(*mut std::ffi::c_void) -> u32,
        get_mix_format: usize,
        get_device_format: usize,
        reset_device_format: usize,
        set_device_format: usize,
        get_processing_period: usize,
        set_processing_period: usize,
        get_share_mode: usize,
        set_share_mode: usize,
        get_property_value: usize,
        set_property_value: usize,
        set_default_endpoint: unsafe extern "system" fn(
            *mut std::ffi::c_void,
            PCWSTR,
            ERole,
        ) -> HRESULT,
    }

    #[repr(C)]
    struct IPolicyConfigRaw {
        vtbl: *const IPolicyConfigVtbl,
    }

    fn ensure_com() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
    }

    unsafe fn pwstr_to_string_and_free(ptr: PWSTR) -> String {
        if ptr.is_null() {
            return String::new();
        }
        let mut len = 0usize;
        while *ptr.0.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(ptr.0, len);
        let s = OsString::from_wide(slice).to_string_lossy().into_owned();
        CoTaskMemFree(Some(ptr.0 as *const std::ffi::c_void));
        s
    }

    unsafe fn get_device_id(dev: &IMMDevice) -> String {
        dev.GetId()
            .map(|p| pwstr_to_string_and_free(p))
            .unwrap_or_default()
    }

    unsafe fn get_device_name(dev: &IMMDevice) -> String {
        if let Ok(store) = dev.OpenPropertyStore(STGM_READ) {
            if let Ok(prop) = store.GetValue(&PKEY_Device_FriendlyName) {
                let s = prop.to_string();
                if !s.is_empty() {
                    return s;
                }
            }
        }
        "Audio Output".to_string()
    }

    unsafe fn get_process_info_with_path(pid: u32) -> (String, String, Option<String>) {
        if pid == 0 {
            return ("System Sounds".to_string(), "system".to_string(), None);
        }
        if let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = [0u16; MAX_PATH as usize];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut size,
            )
            .is_ok();
            let _ = CloseHandle(handle);
            if ok && size > 0 {
                let full = OsString::from_wide(&buf[..size as usize])
                    .to_string_lossy()
                    .into_owned();
                let stem = std::path::Path::new(&full)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("App")
                    .to_string();
                let friendly = prettify_process_name(&stem);
                return (friendly, stem.to_lowercase(), Some(full));
            }
        }
        (format!("App #{pid}"), format!("pid-{pid}"), None)
    }

    unsafe fn get_process_info(pid: u32) -> (String, String) {
        let (name, key, _) = get_process_info_with_path(pid);
        (name, key)
    }

    fn icon_cache() -> &'static Mutex<HashMap<String, Option<String>>> {
        static CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
        CACHE.get_or_init(|| Mutex::new(HashMap::new()))
    }

    fn pid_key_cache() -> &'static Mutex<HashMap<u32, String>> {
        static CACHE: OnceLock<Mutex<HashMap<u32, String>>> = OnceLock::new();
        CACHE.get_or_init(|| Mutex::new(HashMap::new()))
    }

    unsafe fn get_process_key_cached(pid: u32) -> String {
        if pid == 0 {
            return "system".to_string();
        }
        if let Ok(guard) = pid_key_cache().lock() {
            if let Some(cached) = guard.get(&pid) {
                return cached.clone();
            }
        }
        let (_, key) = get_process_info(pid);
        if let Ok(mut guard) = pid_key_cache().lock() {
            if guard.len() > 256 {
                guard.clear();
            }
            guard.insert(pid, key.clone());
        }
        key
    }

    unsafe fn extract_exe_icon_data_url(exe_path: &str) -> Option<String> {
        if let Ok(guard) = icon_cache().lock() {
            if let Some(cached) = guard.get(exe_path) {
                return cached.clone();
            }
        }
        let result = extract_exe_icon_uncached(exe_path);
        if let Ok(mut guard) = icon_cache().lock() {
            guard.insert(exe_path.to_string(), result.clone());
        }
        result
    }

    unsafe fn extract_exe_icon_uncached(exe_path: &str) -> Option<String> {
        let wide: Vec<u16> = std::ffi::OsStr::new(exe_path)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut shfi = SHFILEINFOW::default();
        let res = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut shfi),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if res == 0 || shfi.hIcon.is_invalid() {
            return None;
        }
        let hicon = shfi.hIcon;
        let mut icon_info = ICONINFO::default();
        if GetIconInfo(hicon, &mut icon_info).is_err() {
            let _ = DestroyIcon(hicon);
            return None;
        }

        let mut data_url = None;
        if !icon_info.hbmColor.is_invalid() {
            let mut bmp = BITMAP::default();
            let got = GetObjectW(
                icon_info.hbmColor,
                std::mem::size_of::<BITMAP>() as i32,
                Some(&mut bmp as *mut _ as *mut std::ffi::c_void),
            );
            let width = bmp.bmWidth;
            let height = bmp.bmHeight;
            if got > 0 && width > 0 && height > 0 && width <= 256 && height <= 256 {
                let hdc = CreateCompatibleDC(None);
                if !hdc.is_invalid() {
                    let mut bmi = BITMAPINFO {
                        bmiHeader: BITMAPINFOHEADER {
                            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                            biWidth: width,
                            biHeight: -height,
                            biPlanes: 1,
                            biBitCount: 32,
                            biCompression: BI_RGB.0,
                            ..Default::default()
                        },
                        ..Default::default()
                    };
                    let mut pixels = vec![0u8; (width * height * 4) as usize];
                    let lines = GetDIBits(
                        hdc,
                        icon_info.hbmColor,
                        0,
                        height as u32,
                        Some(pixels.as_mut_ptr() as *mut std::ffi::c_void),
                        &mut bmi,
                        DIB_RGB_COLORS,
                    );
                    let _ = DeleteDC(hdc);
                    if lines > 0 {
                        let mut has_alpha = false;
                        for chunk in pixels.chunks_exact_mut(4) {
                            chunk.swap(0, 2);
                            if chunk[3] != 0 {
                                has_alpha = true;
                            }
                        }
                        if !has_alpha {
                            for chunk in pixels.chunks_exact_mut(4) {
                                if chunk[0] != 0 || chunk[1] != 0 || chunk[2] != 0 {
                                    chunk[3] = 255;
                                }
                            }
                        }
                        let mut png_bytes = Vec::new();
                        let ok_png = {
                            let mut enc = png::Encoder::new(&mut png_bytes, width as u32, height as u32);
                            enc.set_color(png::ColorType::Rgba);
                            enc.set_depth(png::BitDepth::Eight);
                            enc.write_header()
                                .and_then(|mut w| w.write_image_data(&pixels))
                                .is_ok()
                        };
                        if ok_png && !png_bytes.is_empty() {
                            let b64 = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
                            data_url = Some(format!("data:image/png;base64,{b64}"));
                        }
                    }
                }
            }
        }

        if !icon_info.hbmColor.is_invalid() {
            let _ = DeleteObject(icon_info.hbmColor);
        }
        if !icon_info.hbmMask.is_invalid() {
            let _ = DeleteObject(icon_info.hbmMask);
        }
        let _ = DestroyIcon(hicon);
        data_url
    }

    fn prettify_process_name(raw: &str) -> String {
        let lower = raw.to_lowercase();
        match lower.as_str() {
            "chrome" => "Google Chrome".to_string(),
            "msedge" => "Microsoft Edge".to_string(),
            "firefox" => "Firefox".to_string(),
            "brave" => "Brave".to_string(),
            "opera" => "Opera".to_string(),
            "spotify" => "Spotify".to_string(),
            "discord" => "Discord".to_string(),
            "vlc" => "VLC Media Player".to_string(),
            "steam" => "Steam".to_string(),
            "code" => "VS Code".to_string(),
            "obs64" => "OBS Studio".to_string(),
            "teams" | "ms-teams" => "Microsoft Teams".to_string(),
            "zoom" => "Zoom".to_string(),
            _ => {
                let mut chars = raw.chars();
                match chars.next() {
                    None => "App".to_string(),
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                }
            }
        }
    }

    unsafe fn get_enumerator() -> Result<IMMDeviceEnumerator, String> {
        ensure_com();
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())
    }

    pub fn get_audio_state() -> Result<AudioState, String> {
        unsafe {
            let enumerator = get_enumerator()?;
            let default_dev = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(|e| e.to_string())?;

            let default_id = get_device_id(&default_dev);
            let default_name = get_device_name(&default_dev);
            let default_kind = infer_device_kind(&default_name);

            let (master_volume, master_muted) = default_dev
                .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                .ok()
                .map(|ep| {
                    let v = ep.GetMasterVolumeLevelScalar().unwrap_or(0.5);
                    let m = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                    (v, m)
                })
                .unwrap_or((0.5, false));

            let master_peak = if master_muted {
                0.0
            } else {
                default_dev
                    .Activate::<IAudioMeterInformation>(CLSCTX_ALL, None)
                    .ok()
                    .and_then(|m| m.GetPeakValue().ok())
                    .unwrap_or(0.0)
            };

            // Enumerate all active playback devices
            let mut devices = Vec::new();
            if let Ok(collection) = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) {
                let count = collection.GetCount().unwrap_or(0);
                for i in 0..count {
                    if let Ok(dev) = collection.Item(i) {
                        let id = get_device_id(&dev);
                        let name = get_device_name(&dev);
                        let (vol, muted) = dev
                            .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                            .ok()
                            .map(|ep| {
                                (
                                    ep.GetMasterVolumeLevelScalar().unwrap_or(0.5),
                                    ep.GetMute().map(|b| b.as_bool()).unwrap_or(false),
                                )
                            })
                            .unwrap_or((0.5, false));
                        devices.push(PlaybackDevice {
                            is_default: id == default_id,
                            kind: infer_device_kind(&name),
                            id,
                            name,
                            volume: vol,
                            muted,
                        });
                    }
                }
            }

            let sessions = enumerate_sessions(&default_dev);

            Ok(AudioState {
                default_device_id: default_id,
                default_device_name: default_name,
                default_device_kind: default_kind,
                master_volume,
                master_muted,
                master_peak,
                devices,
                sessions,
            })
        }
    }

    unsafe fn enumerate_sessions(default_dev: &IMMDevice) -> Vec<AppAudioSession> {
        let mut grouped: HashMap<String, AppAudioSession> = HashMap::new();

        let mgr: IAudioSessionManager2 = match default_dev.Activate(CLSCTX_ALL, None) {
            Ok(m) => m,
            Err(_) => return Vec::new(),
        };
        let enumerator: IAudioSessionEnumerator = match mgr.GetSessionEnumerator() {
            Ok(e) => e,
            Err(_) => return Vec::new(),
        };

        let count = enumerator.GetCount().unwrap_or(0);
        for i in 0..count {
            let Ok(ctrl) = enumerator.GetSession(i) else {
                continue;
            };
            let state = ctrl.GetState().unwrap_or(AudioSessionStateExpired);
            if state == AudioSessionStateExpired {
                continue;
            }
            let is_active = state == AudioSessionStateActive;

            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let is_system = ctrl2.IsSystemSoundsSession() == windows::Win32::Foundation::S_OK;
            let pid = ctrl2.GetProcessId().unwrap_or(0);

            let (mut display_name, proc_key, exe_path) = if is_system || pid == 0 {
                ("System Sounds".to_string(), "system".to_string(), None)
            } else {
                get_process_info_with_path(pid)
            };
            let icon_data_url = exe_path
                .as_deref()
                .and_then(|p| extract_exe_icon_data_url(p));

            if !is_system {
                if let Ok(raw_name) = ctrl.GetDisplayName() {
                    let dn = pwstr_to_string_and_free(raw_name);
                    if !dn.is_empty() && !dn.starts_with('@') {
                        display_name = dn;
                    }
                }
            }

            let (vol, muted) = ctrl
                .cast::<ISimpleAudioVolume>()
                .ok()
                .map(|sv| {
                    (
                        sv.GetMasterVolume().unwrap_or(1.0),
                        sv.GetMute().map(|b| b.as_bool()).unwrap_or(false),
                    )
                })
                .unwrap_or((1.0, false));

            let peak = if muted {
                0.0
            } else {
                ctrl.cast::<IAudioMeterInformation>()
                    .ok()
                    .and_then(|m| m.GetPeakValue().ok())
                    .unwrap_or(0.0)
            };

            let entry = grouped.entry(proc_key.clone()).or_insert(AppAudioSession {
                key: proc_key.clone(),
                name: display_name,
                process_name: proc_key,
                pid,
                volume: vol,
                muted,
                peak,
                active: is_active,
                is_system,
                icon_data_url: icon_data_url.clone(),
            });
            if entry.icon_data_url.is_none() && icon_data_url.is_some() {
                entry.icon_data_url = icon_data_url;
            }

            if peak > entry.peak {
                entry.peak = peak;
            }
            if is_active {
                entry.active = true;
            }
            entry.volume = entry.volume.max(vol);
            entry.muted = entry.muted && muted;
        }

        let mut list: Vec<AppAudioSession> = grouped.into_values().collect();
        list.sort_by(|a, b| {
            a.is_system
                .cmp(&b.is_system)
                .then(b.active.cmp(&a.active))
                .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        list
    }

    pub fn get_master_volume_mute() -> Result<(f32, bool), String> {
        unsafe {
            let enumerator = get_enumerator()?;
            let default_dev = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(|e| e.to_string())?;
            let ep: IAudioEndpointVolume = default_dev
                .Activate(CLSCTX_ALL, None)
                .map_err(|e| e.to_string())?;
            let vol = ep.GetMasterVolumeLevelScalar().unwrap_or(0.5);
            let muted = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            Ok((vol, muted))
        }
    }

    unsafe fn enumerate_session_meters(default_dev: &IMMDevice) -> Vec<SessionMeter> {
        let mut grouped: HashMap<String, SessionMeter> = HashMap::new();

        let mgr: IAudioSessionManager2 = match default_dev.Activate(CLSCTX_ALL, None) {
            Ok(m) => m,
            Err(_) => return Vec::new(),
        };
        let enumerator: IAudioSessionEnumerator = match mgr.GetSessionEnumerator() {
            Ok(e) => e,
            Err(_) => return Vec::new(),
        };

        let count = enumerator.GetCount().unwrap_or(0);
        for i in 0..count {
            let Ok(ctrl) = enumerator.GetSession(i) else {
                continue;
            };
            let state = ctrl.GetState().unwrap_or(AudioSessionStateExpired);
            if state == AudioSessionStateExpired {
                continue;
            }
            let is_active = state == AudioSessionStateActive;
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let is_system = ctrl2.IsSystemSoundsSession() == windows::Win32::Foundation::S_OK;
            let pid = ctrl2.GetProcessId().unwrap_or(0);
            let proc_key = if is_system || pid == 0 {
                "system".to_string()
            } else {
                get_process_key_cached(pid)
            };

            let (vol, muted) = ctrl
                .cast::<ISimpleAudioVolume>()
                .ok()
                .map(|sv| {
                    (
                        sv.GetMasterVolume().unwrap_or(1.0),
                        sv.GetMute().map(|b| b.as_bool()).unwrap_or(false),
                    )
                })
                .unwrap_or((1.0, false));

            let peak = if muted || !is_active {
                0.0
            } else {
                ctrl.cast::<IAudioMeterInformation>()
                    .ok()
                    .and_then(|m| m.GetPeakValue().ok())
                    .unwrap_or(0.0)
            };

            let entry = grouped.entry(proc_key.clone()).or_insert(SessionMeter {
                key: proc_key,
                volume: vol,
                muted,
                peak,
                active: is_active,
            });
            if peak > entry.peak {
                entry.peak = peak;
            }
            if is_active {
                entry.active = true;
            }
            entry.volume = entry.volume.max(vol);
            entry.muted = entry.muted && muted;
        }

        grouped.into_values().collect()
    }

    pub fn get_live_meters() -> Result<LiveMeters, String> {
        unsafe {
            let enumerator = get_enumerator()?;
            let default_dev = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(|e| e.to_string())?;

            let (master_volume, master_muted) = default_dev
                .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                .ok()
                .map(|ep| {
                    (
                        ep.GetMasterVolumeLevelScalar().unwrap_or(0.5),
                        ep.GetMute().map(|b| b.as_bool()).unwrap_or(false),
                    )
                })
                .unwrap_or((0.5, false));

            let master_peak = if master_muted {
                0.0
            } else {
                default_dev
                    .Activate::<IAudioMeterInformation>(CLSCTX_ALL, None)
                    .ok()
                    .and_then(|m| m.GetPeakValue().ok())
                    .unwrap_or(0.0)
            };

            let sessions = enumerate_session_meters(&default_dev);

            Ok(LiveMeters {
                master_volume,
                master_muted,
                master_peak,
                sessions,
            })
        }
    }

    pub fn set_master_volume(volume: f32) -> Result<(), String> {
        unsafe {
            let enumerator = get_enumerator()?;
            let default_dev = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(|e| e.to_string())?;
            let ep: IAudioEndpointVolume = default_dev
                .Activate(CLSCTX_ALL, None)
                .map_err(|e| e.to_string())?;
            let clamped = volume.clamp(0.0, 1.0);
            ep.SetMasterVolumeLevelScalar(clamped, std::ptr::null())
                .map_err(|e| e.to_string())
        }
    }

    pub fn set_master_mute(muted: bool) -> Result<(), String> {
        unsafe {
            let enumerator = get_enumerator()?;
            let default_dev = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(|e| e.to_string())?;
            let ep: IAudioEndpointVolume = default_dev
                .Activate(CLSCTX_ALL, None)
                .map_err(|e| e.to_string())?;
            ep.SetMute(muted, std::ptr::null())
                .map_err(|e| e.to_string())
        }
    }

    pub fn set_app_volume(session_key: &str, volume: f32) -> Result<(), String> {
        unsafe {
            let enumerator = get_enumerator()?;
            let default_dev = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(|e| e.to_string())?;
            let mgr: IAudioSessionManager2 = default_dev
                .Activate(CLSCTX_ALL, None)
                .map_err(|e| e.to_string())?;
            let list = mgr.GetSessionEnumerator().map_err(|e| e.to_string())?;
            let count = list.GetCount().unwrap_or(0);
            let clamped = volume.clamp(0.0, 1.0);

            for i in 0..count {
                let Ok(ctrl) = list.GetSession(i) else {
                    continue;
                };
                let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                let is_system = ctrl2.IsSystemSoundsSession() == windows::Win32::Foundation::S_OK;
                let pid = ctrl2.GetProcessId().unwrap_or(0);
                let (_, key) = if is_system || pid == 0 {
                    ("System Sounds".to_string(), "system".to_string())
                } else {
                    get_process_info(pid)
                };
                if key == session_key {
                    if let Ok(sv) = ctrl.cast::<ISimpleAudioVolume>() {
                        let _ = sv.SetMasterVolume(clamped, std::ptr::null());
                    }
                }
            }
            Ok(())
        }
    }

    pub fn set_app_mute(session_key: &str, muted: bool) -> Result<(), String> {
        unsafe {
            let enumerator = get_enumerator()?;
            let default_dev = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(|e| e.to_string())?;
            let mgr: IAudioSessionManager2 = default_dev
                .Activate(CLSCTX_ALL, None)
                .map_err(|e| e.to_string())?;
            let list = mgr.GetSessionEnumerator().map_err(|e| e.to_string())?;
            let count = list.GetCount().unwrap_or(0);

            for i in 0..count {
                let Ok(ctrl) = list.GetSession(i) else {
                    continue;
                };
                let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                let is_system = ctrl2.IsSystemSoundsSession() == windows::Win32::Foundation::S_OK;
                let pid = ctrl2.GetProcessId().unwrap_or(0);
                let (_, key) = if is_system || pid == 0 {
                    ("System Sounds".to_string(), "system".to_string())
                } else {
                    get_process_info(pid)
                };
                if key == session_key {
                    if let Ok(sv) = ctrl.cast::<ISimpleAudioVolume>() {
                        let _ = sv.SetMute(muted, std::ptr::null());
                    }
                }
            }
            Ok(())
        }
    }

    pub fn set_default_device(device_id: &str) -> Result<(), String> {
        unsafe {
            ensure_com();
            let unk: windows::core::IUnknown =
                CoCreateInstance(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL)
                    .map_err(|e| format!("CoCreateInstance(IPolicyConfig) failed: {e}"))?;
            let mut raw_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
            let hr = unk.query(&IID_POLICY_CONFIG, &mut raw_ptr);
            if hr.is_err() || raw_ptr.is_null() {
                return Err(format!("QueryInterface(IPolicyConfig) failed: {hr:?}"));
            }
            let policy = raw_ptr as *mut IPolicyConfigRaw;
            let wide: Vec<u16> = std::ffi::OsStr::new(device_id)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let pcw = PCWSTR(wide.as_ptr());
            let vtbl = (*policy).vtbl;
            let _ = ((*vtbl).set_default_endpoint)(raw_ptr, pcw, eConsole);
            let _ = ((*vtbl).set_default_endpoint)(raw_ptr, pcw, eMultimedia);
            let _ = ((*vtbl).set_default_endpoint)(raw_ptr, pcw, eCommunications);
            ((*vtbl).release)(raw_ptr);
            Ok(())
        }
    }
}

#[cfg(not(windows))]
mod win_impl {
    use super::*;

    pub fn get_audio_state() -> Result<AudioState, String> {
        Ok(AudioState {
            default_device_id: "dev-1".to_string(),
            default_device_name: "Studio Headphones (USB DAC)".to_string(),
            default_device_kind: "headphones".to_string(),
            master_volume: 0.68,
            master_muted: false,
            master_peak: 0.24,
            devices: vec![
                PlaybackDevice {
                    id: "dev-1".to_string(),
                    name: "Studio Headphones (USB DAC)".to_string(),
                    is_default: true,
                    volume: 0.68,
                    muted: false,
                    kind: "headphones".to_string(),
                },
                PlaybackDevice {
                    id: "dev-2".to_string(),
                    name: "Desk Monitors (Realtek HD Audio)".to_string(),
                    is_default: false,
                    volume: 0.52,
                    muted: false,
                    kind: "speaker".to_string(),
                },
            ],
            sessions: vec![
                AppAudioSession {
                    key: "spotify".to_string(),
                    name: "Spotify".to_string(),
                    process_name: "spotify".to_string(),
                    pid: 4210,
                    volume: 0.82,
                    muted: false,
                    peak: 0.36,
                    active: true,
                    is_system: false,
                    icon_data_url: None,
                },
                AppAudioSession {
                    key: "discord".to_string(),
                    name: "Discord".to_string(),
                    process_name: "discord".to_string(),
                    pid: 5120,
                    volume: 0.74,
                    muted: false,
                    peak: 0.14,
                    active: true,
                    is_system: false,
                    icon_data_url: None,
                },
            ],
        })
    }

    pub fn get_master_volume_mute() -> Result<(f32, bool), String> {
        Ok((0.68, false))
    }

    pub fn get_live_meters() -> Result<LiveMeters, String> {
        Ok(LiveMeters {
            master_volume: 0.68,
            master_muted: false,
            master_peak: 0.2,
            sessions: vec![],
        })
    }

    pub fn set_master_volume(_volume: f32) -> Result<(), String> {
        Ok(())
    }

    pub fn set_master_mute(_muted: bool) -> Result<(), String> {
        Ok(())
    }

    pub fn set_app_volume(_session_key: &str, _volume: f32) -> Result<(), String> {
        Ok(())
    }

    pub fn set_app_mute(_session_key: &str, _muted: bool) -> Result<(), String> {
        Ok(())
    }

    pub fn set_default_device(_device_id: &str) -> Result<(), String> {
        Ok(())
    }
}

pub use win_impl::*;
