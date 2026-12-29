use std::sync::{Mutex, OnceLock};

use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition};

use crate::engine::Phase;
use crate::models::Snapshot;

#[derive(Default)]
struct TrayCache {
    is_break_icon: Option<bool>,
    title: Option<Option<String>>,
    tooltip: Option<String>,
}

static TRAY_CACHE: Mutex<TrayCache> = Mutex::new(TrayCache {
    is_break_icon: None,
    title: None,
    tooltip: None,
});

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let menu = build_menu(app, false, true)?;
    TrayIconBuilder::with_id("main-tray")
        .icon(icon_for("focus"))
        .icon_as_template(true)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("ocu-guard")
        .on_menu_event(|app, event| {
            let id = event.id().as_ref().to_string();
            handle_menu(app, &id);
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_main(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

fn build_menu(
    app: &AppHandle,
    presentation: bool,
    allow_quit: bool,
) -> tauri::Result<Menu<tauri::Wry>> {
    let open = MenuItem::with_id(app, "open", "打开面板", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "暂停 / 恢复", true, None::<&str>)?;
    let present =
        CheckMenuItem::with_id(app, "present", "演示模式", true, presentation, None::<&str>)?;
    let rest = MenuItem::with_id(app, "rest", "立即休息", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "退出 ocu-guard", allow_quit, None::<&str>)?;
    Menu::with_items(app, &[&open, &pause, &present, &rest, &sep, &quit])
}

pub fn refresh(app: &AppHandle, snap: &Snapshot, rebuild_menu: bool) {
    if let Some(tray) = app.tray_by_id("main-tray") {
        if rebuild_menu {
            if let Ok(menu) = build_menu(app, snap.in_presentation, snap.phase != "break") {
                let _ = tray.set_menu(Some(menu));
            }
        }
        let is_break = snap.phase == "break";
        let title_str = if snap.config.show_menu_bar_time {
            menu_title(snap)
        } else {
            String::new()
        };
        let next_title = if title_str.is_empty() {
            None
        } else {
            Some(title_str)
        };
        let next_tooltip = tooltip(snap);

        let (update_icon, update_title, update_tooltip) =
            if let Ok(mut cache) = TRAY_CACHE.lock() {
                let ui = cache.is_break_icon != Some(is_break);
                let ut = cache.title.as_ref() != Some(&next_title);
                let utt = cache.tooltip.as_ref() != Some(&next_tooltip);
                if ui {
                    cache.is_break_icon = Some(is_break);
                }
                if ut {
                    cache.title = Some(next_title.clone());
                }
                if utt {
                    cache.tooltip = Some(next_tooltip.clone());
                }
                (ui, ut, utt)
            } else {
                (true, true, true)
            };

        if update_icon {
            let _ = tray.set_icon(Some(icon_for(&snap.phase)));
        }
        if update_title {
            let _ = tray.set_title(next_title.as_deref());
        }
        if update_tooltip {
            let _ = tray.set_tooltip(Some(&next_tooltip));
        }
    }
}

fn menu_title(snap: &Snapshot) -> String {
    match snap.phase.as_str() {
        "break" => format!("休{}′", snap.break_remaining.div_ceil(60)),
        "break_pending" => "准备休息".into(),
        "paused" => "暂停".into(),
        "focus" => {
            if snap.queued {
                "休?".into()
            } else {
                let remaining = snap.work_seconds.saturating_sub(snap.focus_seconds);
                format!("{}′", remaining.div_ceil(60))
            }
        }
        _ => String::new(),
    }
}

fn tooltip(snap: &Snapshot) -> String {
    format!(
        "ocu-guard · {}{}",
        snap.status_text,
        if snap.in_meeting { " · 会议" } else { "" }
    )
}

fn handle_menu(app: &AppHandle, id: &str) {
    let shared = app.state::<crate::Shared>();
    match id {
        "open" => toggle_main(app),
        "pause" => {
            if let Ok(mut engine) = shared.engine.lock() {
                engine.toggle_pause();
            }
        }
        "present" => {
            if let Ok(mut engine) = shared.engine.lock() {
                let next = !engine.presentation_on();
                engine.set_presentation(next);
            }
        }
        "rest" => {
            if let Ok(mut engine) = shared.engine.lock() {
                engine.rest_now();
            }
        }
        "quit" => {
            if let Ok(engine) = shared.engine.lock() {
                if engine.phase == Phase::Break {
                    return;
                }
            }
            app.exit(0);
        }
        _ => {}
    }
    let snapshot = if let Ok(engine) = shared.engine.lock() {
        Some(engine.snapshot())
    } else {
        None
    };
    if let Some(snap) = snapshot {
        let _ = app.emit("state", &snap);
        refresh(app, &snap, true);
    }
}

pub fn toggle_main(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    if window.is_visible().unwrap_or(false) {
        let _ = window.hide();
        return;
    }
    crate::arm_blur_guard();
    let _ = app.show();
    if let Ok(Some(monitor)) = window.primary_monitor() {
        let scale = monitor.scale_factor();
        let msize = monitor.size();
        let wsize = window
            .outer_size()
            .unwrap_or(tauri::PhysicalSize::new(400, 620));
        let x = msize.width as i32 - wsize.width as i32 - (14.0 * scale) as i32;
        let y = (30.0 * scale) as i32;
        let _ = window.set_position(PhysicalPosition::new(x.max(0), y));
    }
    let _ = window.show();
    let _ = window.set_focus();
}

fn build_icon_rgba(solid: bool) -> Vec<u8> {
    let size = 22u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let (inner, outer) = if solid {
        (0.0f32, 9.0f32)
    } else {
        (5.4f32, 9.0f32)
    };
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - (size as f32 - 1.0) / 2.0;
            let dy = y as f32 - (size as f32 - 1.0) / 2.0;
            let distance = (dx * dx + dy * dy).sqrt();
            if distance >= inner && distance <= outer {
                let index = ((y * size + x) * 4) as usize;
                rgba[index] = 0;
                rgba[index + 1] = 0;
                rgba[index + 2] = 0;
                rgba[index + 3] = 235;
            }
        }
    }
    rgba
}

fn icon_for(phase: &str) -> Image<'static> {
    static RING_ICON: OnceLock<Vec<u8>> = OnceLock::new();
    static SOLID_ICON: OnceLock<Vec<u8>> = OnceLock::new();
    let bytes = if phase == "break" {
        SOLID_ICON.get_or_init(|| build_icon_rgba(true))
    } else {
        RING_ICON.get_or_init(|| build_icon_rgba(false))
    };
    Image::new_owned(bytes.clone(), 22, 22)
}
