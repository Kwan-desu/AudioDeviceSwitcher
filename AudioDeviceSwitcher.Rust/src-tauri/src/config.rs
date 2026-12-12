use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceConfig {
    pub id: String,
    pub name: String,
    pub badge: String,
    pub quick_switch: bool,
    pub show_in_mixer: bool,
    pub order: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub theme: String,
    pub start_with_windows: bool,
    pub enable_hotkeys: bool,
    pub quick_switch_hotkey: String,
    pub mixer_hotkey: String,
    pub osd_duration_ms: u64,
    pub scroll_step: u32,
    pub devices: Vec<DeviceConfig>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            start_with_windows: false,
            enable_hotkeys: true,
            quick_switch_hotkey: "Ctrl+Shift+S".to_string(),
            mixer_hotkey: "Ctrl+Shift+M".to_string(),
            osd_duration_ms: 1600,
            scroll_step: 4,
            devices: Vec::new(),
        }
    }
}

impl AppConfig {
    fn config_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("AudioDeviceSwitcher").join("rust-config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw) {
                return cfg;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&path, json).map_err(|e| e.to_string())
    }

    pub fn sync_devices(&mut self, active: &[(String, String)]) {
        let already_configured = !self.devices.is_empty();
        let mut next_order = self.devices.len();
        for (id, name) in active {
            let norm = normalize_device_name(name);
            if let Some(existing) = self
                .devices
                .iter_mut()
                .find(|d| d.id == *id || d.name == *name)
            {
                existing.id = id.clone();
                existing.name = name.clone();
            } else if let Some(existing) = self
                .devices
                .iter_mut()
                .find(|d| normalize_device_name(&d.name) == norm)
            {
                // Same hardware replugged into another USB port (e.g. "2- JadeAudio JA11")
                existing.id = id.clone();
                existing.name = name.clone();
            } else {
                let badge = derive_badge(name, next_order);
                self.devices.push(DeviceConfig {
                    id: id.clone(),
                    name: name.clone(),
                    badge,
                    quick_switch: !already_configured,
                    show_in_mixer: !already_configured,
                    order: next_order,
                });
                next_order += 1;
            }
        }
        self.devices.sort_by_key(|d| d.order);
        for (idx, d) in self.devices.iter_mut().enumerate() {
            d.order = idx;
        }
    }
}

fn normalize_device_name(name: &str) -> String {
    // Strip Windows USB re-enumeration prefix inside parentheses: "Headphones (2- JadeAudio JA11)" -> "headphones (jadeaudio ja11)"
    let lower = name.trim().to_lowercase();
    if let Some(open) = lower.find('(') {
        let prefix = &lower[..=open];
        let rest = &lower[open + 1..];
        let trimmed = rest.trim_start();
        let mut chars = trimmed.chars().peekable();
        let mut digits = 0usize;
        while let Some(&c) = chars.peek() {
            if c.is_ascii_digit() {
                digits += 1;
                chars.next();
            } else {
                break;
            }
        }
        if digits > 0 {
            let after_digits = &trimmed[digits..];
            if let Some(stripped) = after_digits.strip_prefix("- ") {
                return format!("{prefix}{stripped}");
            }
        }
    }
    lower
}

fn derive_badge(name: &str, index: usize) -> String {
    let lower = name.to_lowercase();
    if lower.contains("headphone")
        || lower.contains("headset")
        || lower.contains("ear")
        || lower.contains("airpod")
        || lower.contains("buds")
    {
        "HP".to_string()
    } else if lower.contains("speaker") || lower.contains("realtek") {
        "SPK".to_string()
    } else if lower.contains("hdmi")
        || lower.contains("display")
        || lower.contains("monitor")
        || lower.contains("nvidia")
    {
        "MON".to_string()
    } else if lower.contains("usb") || lower.contains("dac") {
        "DAC".to_string()
    } else {
        format!("OUT {}", index + 1)
    }
}

