<div align="center">

# ocu-guard

**A lightweight, privacy-first macOS menu bar app for enforced eye breaks, meeting awareness, and smart TV presentation detection.**

**English** | [简体中文](./README.zh-CN.md) | [日本語](./README.ja.md) | [한국어](./README.ko.md)

[![Platform](https://img.shields.io/badge/platform-macOS%2012%2B-black?logo=apple)](https://github.com/linuxc233/ocu-guard/releases)
[![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%20v2%20%2B%20Rust%20%2B%20Vue%203-24C8DB)](https://v2.tauri.app/)
[![License: MIT](https://img.shields.io/badge/license-MIT-green.svg)](./LICENSE)

</div>

---

## Overview

`ocu-guard` helps protect your eyes and posture during long coding or desk sessions by automatically locking your Mac when a focus cycle completes—while staying smart enough never to interrupt your meetings or presentations.

Built natively for macOS with **Rust (Tauri v2)** and **Vue 3**, it runs entirely offline with minimal CPU/memory footprint and stores all statistics locally in a private SQLite database.

## Key Features

- **Enforced Lock-Screen Eye Breaks**
  - Automatically locks your Mac after your configured work duration (default `40 min` work / `3 min` break) using macOS native lock APIs.
  - Configurable **emergency unlock escape threshold** (default `3` consecutive unlocks to release early; set to `0` to enforce completing the full break).
  - One-click rhythm presets in Settings (`Standard 40/3`, `Pomodoro 25/5`, `Deep Work 50/5`) plus daily delay quota.
- **Smart Meeting Awareness**
  - Detects active meetings via **CoreAudio** (microphone), **CoreMediaIO** (camera), and **NSWorkspace** (frontmost meeting apps such as Zoom, Microsoft Teams, Tencent Meeting, Feishu, DingTalk, WeChat).
  - Automatically defers breaks while in a meeting and starts a 3-minute grace countdown once the meeting ends.
  - Remembers your per-app confirmation for unknown apps using mic/camera.
- **Single External TV Auto-Presentation & Workstation Display Lock**
  - Combines **CoreGraphics** and **CoreDisplay** signals (television mode flags, underscan support, AirPlay, display metadata, and physical dimensions) to distinguish TVs from desktop monitors.
  - **Only when a single external display is connected and identified as a TV** (and not in your locked workstation list): pops up a floating prompt with a **5-second countdown** and automatically enters Presentation Mode if not cancelled.
  - Regular desktop monitors and multi-monitor workstations never trigger popups or auto-presentation.
  - **Hardware-Code Workstation Lock**: Lock your desk monitors by permanent EDID hardware code (`vendor:model:serial`) with one click in Settings. Returning to your workstation or unplugging the TV automatically exits TV-triggered Presentation Mode.
- **Idle & Sedentary Awareness**
  - Automatically pauses the timer when you step away and resets the cycle after extended idle time.
  - Sends gentle sedentary reminders to stand up and stretch.
- **Local Statistics & Clean Glass UI**
  - 7-day, 30-day, and 6-month focus/break/meeting trends powered by fast batched SQLite queries.
  - Soft, rounded macOS translucent UI with smooth transitions, first-run quick guide, and real-time contextual guidance.
- **Low Resource Usage & Privacy First**
  - Adaptive background polling (slows down automatically when the panel is hidden or screen is locked), combined CoreAudio probing, cached tray bitmaps, and event-driven stats refreshes.
  - **100% offline—zero telemetry, zero network requests.**
  - Strict Content Security Policy (CSP) and owner-only permissions (`0700` data directory, `0600` SQLite database).

## Download & Installation

1. Go to [GitHub Releases](https://github.com/linuxc233/ocu-guard/releases/latest) and download the latest macOS `.dmg` installer (`ocu-guard_0.1.0_aarch64.dmg` for Apple Silicon).
2. Open the `.dmg` file and drag **`ocu-guard.app`** into **`Applications`**.
3. **First Launch (Unsigned Open-Source Build)**:
   If macOS Gatekeeper warns that the app is from an unidentified developer, clear the quarantine attribute in Terminal:
   ```bash
   xattr -cr /Applications/ocu-guard.app
   ```
   Then launch `ocu-guard` from Applications.

> **Requirements:** macOS 12.0 (Monterey) or later. The prebuilt release targets Apple Silicon (`aarch64`). Intel Mac users can build from source in minutes.

## Global Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `⌘ ⇧ P` | Pause / Resume focus timer |
| `⌘ ⇧ D` | Toggle Presentation Mode |
| `⌘ ⇧ B` | Start a break immediately |

## Build from Source

### Prerequisites
- macOS 12+ with Xcode Command Line Tools
- [Node.js](https://nodejs.org/) 20+
- [Rust](https://rustup.rs/) 1.77+

### Commands

```bash
# Install frontend dependencies
npm install

# Run in development mode
npm run tauri dev

# Run frontend typecheck + build and Rust tests
npm run build
cd src-tauri && cargo test

# Build release .app and .dmg bundles
npm run build:release
```

Built artifacts will be placed under:
- `src-tauri/target/release/bundle/macos/ocu-guard.app`
- `src-tauri/target/release/bundle/dmg/ocu-guard_<version>_aarch64.dmg`

## Privacy & Security

- All data is stored locally in `~/Library/Application Support/com.ocuguard.app/ocu-guard.db` with `0600` (owner-only) permissions.
- No analytics, no crash uploads, no external API calls.
- Clearing history in Settings only deletes session/event statistics and meeting-app memory—your rhythm settings and locked workstation display codes remain untouched.

## License

Licensed under the [MIT License](./LICENSE).
