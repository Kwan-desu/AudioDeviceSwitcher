mod audio;
mod config;
mod startup;

use audio::{AudioState, LiveMeters};
use config::AppConfig;
use serde::Serialize;
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, RunEvent, WebviewUrl,
    WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

struct SharedState {
    config: Mutex<AppConfig>,
    click_guard: Mutex<ClickGuard>,
    last_mixer_shown: Mutex<Instant>,
    last_mixer_hidden: Mutex<Instant>,
    last_mixer_height: AtomicU32,
    pending_osd: Mutex<Option<OsdPayload>>,
    last_tray_tier: AtomicU8,
    last_tray_pct: AtomicU8,
}

fn tray_tier_for(volume: f32, muted: bool) -> u8 {
    if muted || volume <= 0.005 {
        0
    } else if volume <= 0.33 {
        1
    } else if volume <= 0.66 {
        2
    } else {
        3
    }
}

fn tray_icon_bytes_for_tier(tier: u8) -> &'static [u8] {
    match tier {
        0 => include_bytes!("../icons/tray-muted.png"),
        1 => include_bytes!("../icons/tray-low.png"),
        2 => include_bytes!("../icons/tray-mid.png"),
        _ => include_bytes!("../icons/tray-high.png"),
    }
}

fn sync_tray_visual(app: &AppHandle, volume: f32, muted: bool) {
    let tier = tray_tier_for(volume, muted);
    let pct = if muted { 255u8 } else { (volume.clamp(0.0, 1.0) * 100.0).round() as u8 };
    let shared = app.state::<Arc<SharedState>>();
    let prev_tier = shared.last_tray_tier.swap(tier, Ordering::Relaxed);
    let prev_pct = shared.last_tray_pct.swap(pct, Ordering::Relaxed);
    if prev_tier == tier && prev_pct == pct {
        return;
    }
    if let Some(tray) = app.tray_by_id("main-tray") {
        if prev_tier != tier {
            if let Ok(img) = tauri::image::Image::from_bytes(tray_icon_bytes_for_tier(tier)) {
                let _ = tray.set_icon(Some(img));
            }
        }
        if prev_pct != pct {
            let tip = if muted {
                "AudioSwitch — Muted • Click: Mixer • Double-click: Switch".to_string()
            } else {
                format!("AudioSwitch — {pct}% • Click: Mixer • Double-click: Switch")
            };
            let _ = tray.set_tooltip(Some(tip));
        }
    }
}

struct ClickGuard {
    pending_token: u64,
    last_click_down: Option<Instant>,
    last_double_click: Option<Instant>,
    suppress_next_open: bool,
}

#[cfg(windows)]
fn disable_window_transitions(win: &tauri::WebviewWindow) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED};
    if let Ok(hwnd) = win.hwnd() {
        let disable: u32 = 1;
        unsafe {
            let _ = DwmSetWindowAttribute(
                HWND(hwnd.0),
                DWMWA_TRANSITIONS_FORCEDISABLED,
                &disable as *const u32 as *const _,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }
}

#[cfg(not(windows))]
fn disable_window_transitions(_win: &tauri::WebviewWindow) {}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct OsdPayload {
    title: String,
    subtitle: String,
    kind: String,
    volume: Option<u32>,
    duration_ms: u64,
}

fn position_mixer_near_tray(app: &AppHandle, width: u32, height: u32) {
    if let Some(win) = app.get_webview_window("mixer") {
        if let Ok(Some(monitor)) = win.primary_monitor() {
            let work = monitor.work_area();
            let scale = monitor.scale_factor();
            let phys_w = (width as f64 * scale).round() as i32;
            let phys_h = (height as f64 * scale).round() as i32;
            let margin = (14.0 * scale).round() as i32;
            let x = work.position.x + work.size.width as i32 - phys_w - margin;
            let y = work.position.y + work.size.height as i32 - phys_h - margin;
            let _ = win.set_size(PhysicalSize::new(phys_w as u32, phys_h as u32));
            let _ = win.set_position(PhysicalPosition::new(x, y));
        }
    }
}

fn position_osd(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("osd") {
        if let Ok(Some(monitor)) = win.primary_monitor() {
            let work = monitor.work_area();
            let scale = monitor.scale_factor();
            let phys_w = (360.0 * scale).round() as i32;
            let phys_h = (88.0 * scale).round() as i32;
            let margin_bottom = (28.0 * scale).round() as i32;
            let x = work.position.x + (work.size.width as i32 - phys_w) / 2;
            let y = work.position.y + work.size.height as i32 - phys_h - margin_bottom;
            let _ = win.set_size(PhysicalSize::new(phys_w as u32, phys_h as u32));
            let _ = win.set_position(PhysicalPosition::new(x, y));
        }
    }
}

fn show_osd(app: &AppHandle, title: String, subtitle: String, kind: String, volume: Option<u32>) {
    let shared = app.state::<Arc<SharedState>>();
    let duration_ms = shared
        .config
        .lock()
        .map(|c| c.osd_duration_ms)
        .unwrap_or(1600);

    let payload = OsdPayload {
        title,
        subtitle,
        kind,
        volume,
        duration_ms,
    };

    if let Ok(mut slot) = shared.pending_osd.lock() {
        *slot = Some(payload.clone());
    }

    if let Some(win) = app.get_webview_window("osd") {
        position_osd(app);
        let _ = win.show();
        let _ = win.emit("osd-show", payload);
        return;
    }

    let app_handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(win) = app_handle.get_webview_window("osd") {
            position_osd(&app_handle);
            let _ = win.show();
            let _ = win.emit("osd-show", payload);
            return;
        }
        if let Ok(win) = WebviewWindowBuilder::new(&app_handle, "osd", WebviewUrl::App("index.html".into()))
            .title("AudioSwitch OSD")
            .inner_size(360.0, 88.0)
            .resizable(false)
            .decorations(false)
            .transparent(true)
            .always_on_top(true)
            .skip_taskbar(true)
            .focused(false)
            .shadow(false)
            .visible(false)
            .build()
        {
            disable_window_transitions(&win);
            position_osd(&app_handle);
            let _ = win.show();
        }
    });
}

fn hide_mixer_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("mixer") {
        if win.is_visible().unwrap_or(false) {
            let _ = win.hide();
            let _ = win.emit("mixer-closed", ());
            if let Ok(mut ts) = app.state::<Arc<SharedState>>().last_mixer_hidden.lock() {
                *ts = Instant::now();
            }
        }
    }
}

fn toggle_mixer_window(app: &AppHandle) {
    let Some(win) = app.get_webview_window("mixer") else {
        return;
    };
    if win.is_visible().unwrap_or(false) {
        hide_mixer_window(app);
        return;
    }

    let shared = app.state::<Arc<SharedState>>();
    if let Ok(mut ts) = shared.last_mixer_shown.lock() {
        *ts = Instant::now();
    }
    let height = shared.last_mixer_height.load(Ordering::Relaxed).clamp(240, 620);
    position_mixer_near_tray(app, 368, height);
    let _ = win.show();
    let _ = win.set_focus();
    let _ = win.emit("mixer-opened", ());
}

fn show_settings_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("settings") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
        return;
    }

    if let Ok(win) = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("index.html".into()))
        .title("AudioSwitch")
        .inner_size(860.0, 620.0)
        .min_inner_size(720.0, 520.0)
        .resizable(true)
        .decorations(false)
        .transparent(true)
        .center()
        .shadow(false)
        .visible(true)
        .build()
    {
        let _ = win.set_focus();
    }
}

fn perform_quick_switch(app: &AppHandle) -> Result<String, String> {
    let state = audio::get_audio_state()?;
    let shared = app.state::<Arc<SharedState>>();

    let target = {
        let mut cfg = shared.config.lock().map_err(|e| e.to_string())?;
        let pairs: Vec<(String, String)> = state
            .devices
            .iter()
            .map(|d| (d.id.clone(), d.name.clone()))
            .collect();
        cfg.sync_devices(&pairs);
        let _ = cfg.save();

        let any_configured_qs = cfg.devices.iter().any(|c| c.quick_switch);

        // Use devices marked for Quick Switch in user's configured order.
        // Only fall back to all devices if the user has none marked at all.
        let mut candidates: Vec<(&audio::PlaybackDevice, usize)> = if any_configured_qs {
            state
                .devices
                .iter()
                .filter_map(|d| {
                    cfg.devices
                        .iter()
                        .find(|c| c.id == d.id && c.quick_switch)
                        .map(|c| (d, c.order))
                })
                .collect()
        } else {
            state
                .devices
                .iter()
                .enumerate()
                .map(|(i, d)| (d, i))
                .collect()
        };

        candidates.sort_by_key(|(_, order)| *order);

        if candidates.is_empty() {
            return Err("No Quick Switch devices are currently connected.".to_string());
        }

        let next = if candidates.len() == 1 {
            let only = candidates[0].0;
            if only.id == state.default_device_id {
                return Err("Only one Quick Switch device is currently connected.".to_string());
            }
            only
        } else {
            let current_idx = candidates
                .iter()
                .position(|(d, _)| d.id == state.default_device_id);
            match current_idx {
                Some(idx) => candidates[(idx + 1) % candidates.len()].0,
                None => candidates[0].0,
            }
        };
        (next.id.clone(), next.name.clone(), next.kind.clone(), (next.volume * 100.0).round() as u32)
    };

    audio::set_default_device(&target.0)?;
    show_osd(
        app,
        "Output Switched".to_string(),
        target.1.clone(),
        target.2,
        Some(target.3),
    );
    let _ = app.emit("audio-device-changed", &target.0);
    Ok(target.1)
}

fn register_hotkeys(app: &AppHandle, cfg: &AppConfig) {
    let _ = app.global_shortcut().unregister_all();
    if !cfg.enable_hotkeys {
        return;
    }
    if !cfg.quick_switch_hotkey.trim().is_empty() {
        let handle = app.clone();
        let _ = app.global_shortcut().on_shortcut(
            cfg.quick_switch_hotkey.as_str(),
            move |_app, _shortcut, event| {
                if event.state == ShortcutState::Pressed {
                    let _ = perform_quick_switch(&handle);
                }
            },
        );
    }
    if !cfg.mixer_hotkey.trim().is_empty() {
        let handle = app.clone();
        let _ = app.global_shortcut().on_shortcut(
            cfg.mixer_hotkey.as_str(),
            move |_app, _shortcut, event| {
                if event.state == ShortcutState::Pressed {
                    toggle_mixer_window(&handle);
                }
            },
        );
    }
}

#[tauri::command]
fn get_audio_state(app: AppHandle) -> Result<AudioState, String> {
    let state = audio::get_audio_state()?;
    let shared = app.state::<Arc<SharedState>>();
    let synced_cfg = if let Ok(mut cfg) = shared.config.lock() {
        let pairs: Vec<(String, String)> = state
            .devices
            .iter()
            .map(|d| (d.id.clone(), d.name.clone()))
            .collect();
        cfg.sync_devices(&pairs);
        let _ = cfg.save();
        Some(cfg.clone())
    } else {
        None
    };
    if let Some(cfg) = synced_cfg {
        let _ = app.emit("config-updated", &cfg);
    }
    Ok(state)
}

#[tauri::command]
fn get_live_meters() -> Result<LiveMeters, String> {
    audio::get_live_meters()
}

#[tauri::command]
fn set_default_device(app: AppHandle, device_id: String, device_name: String, device_kind: String) -> Result<(), String> {
    audio::set_default_device(&device_id)?;
    show_osd(&app, "Output Switched".to_string(), device_name, device_kind, None);
    let _ = app.emit("audio-device-changed", &device_id);
    Ok(())
}

#[tauri::command]
fn quick_switch(app: AppHandle) -> Result<String, String> {
    perform_quick_switch(&app)
}

#[tauri::command]
fn set_master_volume(app: AppHandle, volume: f32) -> Result<(), String> {
    audio::set_master_volume(volume)?;
    sync_tray_visual(&app, volume, false);
    Ok(())
}

#[tauri::command]
fn set_master_mute(app: AppHandle, muted: bool) -> Result<(), String> {
    audio::set_master_mute(muted)?;
    if let Ok(m) = audio::get_live_meters() {
        sync_tray_visual(&app, m.master_volume, muted);
    }
    Ok(())
}

#[tauri::command]
fn set_app_volume(session_key: String, volume: f32) -> Result<(), String> {
    audio::set_app_volume(&session_key, volume)
}

#[tauri::command]
fn set_app_mute(session_key: String, muted: bool) -> Result<(), String> {
    audio::set_app_mute(&session_key, muted)
}

#[tauri::command]
fn get_config(app: AppHandle) -> Result<AppConfig, String> {
    let shared = app.state::<Arc<SharedState>>();
    let cfg = shared.config.lock().map_err(|e| e.to_string())?.clone();
    Ok(cfg)
}

#[tauri::command]
fn save_config(app: AppHandle, config: AppConfig) -> Result<(), String> {
    config.save()?;
    let _ = startup::set_startup_enabled(config.start_with_windows);
    register_hotkeys(&app, &config);
    let shared = app.state::<Arc<SharedState>>();
    if let Ok(mut guard) = shared.config.lock() {
        *guard = config.clone();
    }
    let _ = app.emit("config-updated", &config);
    Ok(())
}

#[tauri::command]
fn open_settings(app: AppHandle) {
    if let Some(mixer) = app.get_webview_window("mixer") {
        let _ = mixer.hide();
    }
    show_settings_window(&app);
}

#[tauri::command]
fn hide_mixer(app: AppHandle) {
    hide_mixer_window(&app);
}

#[tauri::command]
fn hide_osd(app: AppHandle) {
    if let Ok(mut slot) = app.state::<Arc<SharedState>>().pending_osd.lock() {
        *slot = None;
    }
    if let Some(osd) = app.get_webview_window("osd") {
        let _ = osd.destroy();
    }
}

#[tauri::command]
fn get_pending_osd(app: AppHandle) -> Option<OsdPayload> {
    app.state::<Arc<SharedState>>()
        .pending_osd
        .lock()
        .ok()
        .and_then(|mut slot| slot.take())
}

#[tauri::command]
fn resize_mixer(app: AppHandle, height: u32) {
    let clamped = height.clamp(240, 620);
    app.state::<Arc<SharedState>>()
        .last_mixer_height
        .store(clamped, Ordering::Relaxed);
    position_mixer_near_tray(&app, 368, clamped);
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_cfg = AppConfig::load();
    let shared = Arc::new(SharedState {
        config: Mutex::new(initial_cfg.clone()),
        click_guard: Mutex::new(ClickGuard {
            pending_token: 0,
            last_click_down: None,
            last_double_click: None,
            suppress_next_open: false,
        }),
        last_mixer_shown: Mutex::new(Instant::now() - Duration::from_secs(10)),
        last_mixer_hidden: Mutex::new(Instant::now() - Duration::from_secs(10)),
        last_mixer_height: AtomicU32::new(340),
        pending_osd: Mutex::new(None),
        last_tray_tier: AtomicU8::new(255),
        last_tray_pct: AtomicU8::new(254),
    });

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(shared.clone())
        .invoke_handler(tauri::generate_handler![
            get_audio_state,
            get_live_meters,
            set_default_device,
            quick_switch,
            set_master_volume,
            set_master_mute,
            set_app_volume,
            set_app_mute,
            get_config,
            save_config,
            open_settings,
            hide_mixer,
            hide_osd,
            get_pending_osd,
            resize_mixer,
            quit_app,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();

            // Register global shortcuts
            register_hotkeys(&handle, &initial_cfg);

            // Start silently in the system tray by default (only open settings if --show is passed)
            let show_on_start = std::env::args().any(|a| a == "--show");
            if show_on_start {
                show_settings_window(&handle);
            }

            // Disable slow native Windows DWM open/close animations on flyout window
            // Auto-hide mixer when it loses focus (with 180ms open grace period)
            if let Some(mixer) = app.get_webview_window("mixer") {
                disable_window_transitions(&mixer);
                let mixer_clone = mixer.clone();
                let shared_for_blur = shared.clone();
                mixer.on_window_event(move |event| {
                    if let WindowEvent::Focused(false) = event {
                        let elapsed = shared_for_blur
                            .last_mixer_shown
                            .lock()
                            .map(|t| t.elapsed())
                            .unwrap_or(Duration::from_secs(1));
                        if elapsed > Duration::from_millis(180) && mixer_clone.is_visible().unwrap_or(false) {
                            let _ = mixer_clone.hide();
                            let _ = mixer_clone.emit("mixer-closed", ());
                            if let Ok(mut ts) = shared_for_blur.last_mixer_hidden.lock() {
                                *ts = Instant::now();
                            }
                        }
                    }
                });
            }

            // Build system tray
            let open_mixer_item = MenuItem::with_id(app, "mixer", "Open Volume Mixer", true, None::<&str>)?;
            let switch_item = MenuItem::with_id(app, "switch", "Quick Switch Output", true, None::<&str>)?;
            let settings_item = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit AudioSwitch", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_mixer_item, &switch_item, &settings_item, &quit_item])?;

            let initial_tier = audio::get_master_volume_mute()
                .map(|(v, m)| tray_tier_for(v, m))
                .unwrap_or(3);
            shared.last_tray_tier.store(initial_tier, Ordering::Relaxed);
            let tray_icon = tauri::image::Image::from_bytes(tray_icon_bytes_for_tier(initial_tier))
                .unwrap_or_else(|_| app.default_window_icon().unwrap().clone());

            // Lightweight background watcher: reads only master volume/mute (no session enumeration)
            let watcher_handle = handle.clone();
            std::thread::spawn(move || loop {
                if let Ok((vol, muted)) = audio::get_master_volume_mute() {
                    sync_tray_visual(&watcher_handle, vol, muted);
                }
                std::thread::sleep(Duration::from_millis(1000));
            });

            let tray_shared = shared.clone();
            let _tray = TrayIconBuilder::with_id("main-tray")
                .icon(tray_icon)
                .tooltip("AudioSwitch — Click: Mixer • Double-click: Switch")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "mixer" => toggle_mixer_window(app),
                    "switch" => {
                        let _ = perform_quick_switch(app);
                    }
                    "settings" => show_settings_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(move |tray, event| match event {
                    TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    } => {
                        let should_trigger = {
                            let Ok(mut guard) = tray_shared.click_guard.lock() else {
                                return;
                            };
                            guard.pending_token = guard.pending_token.wrapping_add(1);
                            guard.suppress_next_open = true;
                            guard.last_click_down = None;
                            let already_fired = guard
                                .last_double_click
                                .map(|t| t.elapsed() < Duration::from_millis(400))
                                .unwrap_or(false);
                            if !already_fired {
                                guard.last_double_click = Some(Instant::now());
                            }
                            !already_fired
                        };
                        if should_trigger {
                            let app_handle = tray.app_handle().clone();
                            hide_mixer_window(&app_handle);
                            std::thread::spawn(move || {
                                if let Err(msg) = perform_quick_switch(&app_handle) {
                                    show_osd(&app_handle, "Quick Switch".to_string(), msg, "speaker".to_string(), None);
                                }
                            });
                        }
                    }
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Down,
                        ..
                    } => {
                        // Also detect rapid double-click manually in case Windows suppresses WM_LBUTTONDBLCLK
                        let manual_dbl = {
                            let Ok(mut guard) = tray_shared.click_guard.lock() else {
                                return;
                            };
                            let is_rapid = guard
                                .last_click_down
                                .map(|t| t.elapsed() < Duration::from_millis(320))
                                .unwrap_or(false);
                            let recently_switched = guard
                                .last_double_click
                                .map(|t| t.elapsed() < Duration::from_millis(400))
                                .unwrap_or(false);
                            if is_rapid && !recently_switched {
                                guard.pending_token = guard.pending_token.wrapping_add(1);
                                guard.last_double_click = Some(Instant::now());
                                guard.last_click_down = None;
                                guard.suppress_next_open = true;
                                true
                            } else {
                                guard.last_click_down = Some(Instant::now());
                                false
                            }
                        };
                        if manual_dbl {
                            let app_handle = tray.app_handle().clone();
                            hide_mixer_window(&app_handle);
                            std::thread::spawn(move || {
                                if let Err(msg) = perform_quick_switch(&app_handle) {
                                    show_osd(&app_handle, "Quick Switch".to_string(), msg, "speaker".to_string(), None);
                                }
                            });
                            return;
                        }

                        let is_open = tray
                            .app_handle()
                            .get_webview_window("mixer")
                            .and_then(|w| w.is_visible().ok())
                            .unwrap_or(false);
                        let just_hidden = tray_shared
                            .last_mixer_hidden
                            .lock()
                            .map(|t| t.elapsed() < Duration::from_millis(280))
                            .unwrap_or(false);
                        if is_open || just_hidden {
                            if let Ok(mut guard) = tray_shared.click_guard.lock() {
                                guard.pending_token = guard.pending_token.wrapping_add(1);
                                guard.suppress_next_open = true;
                            }
                            if is_open {
                                hide_mixer_window(tray.app_handle());
                            }
                        } else if let Ok(mut guard) = tray_shared.click_guard.lock() {
                            guard.suppress_next_open = false;
                        }
                    }
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } => {
                        let just_hidden = tray_shared
                            .last_mixer_hidden
                            .lock()
                            .map(|t| t.elapsed() < Duration::from_millis(280))
                            .unwrap_or(false);
                        let token = {
                            let Ok(mut guard) = tray_shared.click_guard.lock() else {
                                return;
                            };
                            if guard.suppress_next_open {
                                guard.suppress_next_open = false;
                                return;
                            }
                            if just_hidden {
                                return;
                            }
                            if let Some(last) = guard.last_double_click {
                                if last.elapsed() < Duration::from_millis(400) {
                                    return;
                                }
                            }
                            guard.pending_token = guard.pending_token.wrapping_add(1);
                            guard.pending_token
                        };
                        let app_handle = tray.app_handle().clone();
                        let guard_ref = tray_shared.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_millis(210));
                            let should_open = guard_ref
                                .click_guard
                                .lock()
                                .map(|g| g.pending_token == token)
                                .unwrap_or(false);
                            if should_open {
                                toggle_mixer_window(&app_handle);
                            }
                        });
                    }
                    _ => {}
                })
                .build(app)?;

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building AudioSwitch")
        .run(|_app, event| {
            if let RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_none() {
                    api.prevent_exit();
                }
            }
        });
}
