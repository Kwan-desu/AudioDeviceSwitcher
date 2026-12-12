<div align="center">

# AudioSwitch (Audio Device Switcher)

**A lightweight, single-file Windows 11/10 audio device switcher and per-application volume mixer built with Rust, Tauri v2, React, and Tailwind CSS.**

[![Platform](https://img.shields.io/badge/Platform-Windows%2011%20%7C%2010-0078D4?style=flat-square&logo=windows&logoColor=white)](#)
[![Rust](https://img.shields.io/badge/Backend-Rust%20%2B%20Tauri%20v2-DEA584?style=flat-square&logo=rust&logoColor=white)](#)
[![Build](https://github.com/Kwan-desu/AudioDeviceSwitcher/actions/workflows/build.yml/badge.svg)](https://github.com/Kwan-desu/AudioDeviceSwitcher/actions/workflows/build.yml)
[![Release](https://img.shields.io/github/v/release/Kwan-desu/AudioDeviceSwitcher?style=flat-square&color=2EA44F)](https://github.com/Kwan-desu/AudioDeviceSwitcher/releases/latest)

[Download Latest Release](#-installation) • [Features](#-features) • [Controls & Shortcuts](#%EF%B8%8F-controls--shortcuts) • [Build from Source](#%EF%B8%8F-building-from-source) • [Report Bug](https://github.com/Kwan-desu/AudioDeviceSwitcher/issues)

</div>

---

## Features

- **Single-File Portable EXE (~3.7 MB)** — Self-contained Rust + Tauri v2 binary with embedded frontend assets and icons. No installer or .NET runtime required (uses Windows' built-in Edge WebView2).
- **Live Per-Application Volume Mixer** — Adjust or mute individual apps (Discord, Spotify, Chrome, games) directly from the system tray with real-time WASAPI peak meters, native app icons (`SHGetFileInfoW`), and mouse-wheel volume scrolling.
- **Dynamic System Tray Volume Icon** — Tray glyph updates automatically across 4 visual tiers (muted, 1-wave, 2-wave, 3-wave) with live percentage tooltip, reacting to both in-app faders and hardware volume keys.
- **Reliable Quick Switch & USB Re-enumeration Resilience** — Cycle strictly through your selected Quick Switch devices via tray double-click or global hotkey (`Ctrl + Shift + S`), automatically preserving settings even when Windows re-enumerates USB DACs (`2- ...`, `3- ...`).
- **Clean Carbon Dark & Light Themes** — Solid, high-contrast dark theme with collapsible Output Devices picker (minimized by default for faster app mixer access) and a crisp click-through OSD.
- **Low Resource Footprint** — Starts silently in the system tray, lazily creates and destroys Settings & OSD windows on demand, and pauses VU meter polling whenever the mixer is hidden.

---

## Controls & Shortcuts

| Action | Default Trigger |
| :--- | :--- |
| **Open / Close Volume Mixer** | Single left-click tray icon or `Ctrl + Shift + M` |
| **Quick Switch Output Device** | Double left-click tray icon or `Ctrl + Shift + S` |
| **Adjust Volume** | Drag fader or scroll mouse wheel over master or any app row |
| **Mute / Unmute** | Click the speaker button on master or any app row |
| **Close Volume Mixer** | Press `Esc`, click the tray icon again, or click outside |

---

## Installation

1. Download **[AudioDeviceSwitcher.exe](https://github.com/Kwan-desu/AudioDeviceSwitcher/releases/latest/download/AudioDeviceSwitcher.exe)** from the [Releases](https://github.com/Kwan-desu/AudioDeviceSwitcher/releases/latest) page.
2. Place `AudioDeviceSwitcher.exe` anywhere on your PC and run it.
3. Right-click the tray icon → **Settings** (or click the gear icon in the mixer) to configure Quick Switch devices, ordering, hotkeys, and **Start with Windows**.

---

## Building from Source

Requires **Windows 10/11**, **Node.js 20+**, **Rust (stable)**, and **Visual Studio 2022 Build Tools (C++ / MSVC)**.

```powershell
# Clone the repository
git clone https://github.com/Kwan-desu/AudioDeviceSwitcher.git
cd AudioDeviceSwitcher\AudioDeviceSwitcher.Rust

# Install & build frontend
npm ci
npm run build

# Build standalone release executable
cd src-tauri
cargo build --release

# Output binary:
# target\release\audio-device-switcher-rust.exe
```

---

## Project Structure

- [`AudioDeviceSwitcher.Rust/src/`](AudioDeviceSwitcher.Rust/src/) — React + TypeScript + Tailwind CSS frontend (`MixerView`, `SettingsView`, `OsdView`, `VolumeFader`).
- [`AudioDeviceSwitcher.Rust/src-tauri/`](AudioDeviceSwitcher.Rust/src-tauri/) — Rust + Tauri v2 backend (`audio.rs` WASAPI/CoreAudio + app icon extraction, `config.rs`, `startup.rs`, `lib.rs`).
- [`.github/workflows/build.yml`](.github/workflows/build.yml) — Automated Windows release build & GitHub Release publishing.

---

## Contributing & License

Contributions, bug reports, and feature ideas are welcome on the [Issues](https://github.com/Kwan-desu/AudioDeviceSwitcher/issues) page.
