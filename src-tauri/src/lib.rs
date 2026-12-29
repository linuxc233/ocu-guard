mod db;
mod engine;
mod locker;
mod models;
mod sensors;
mod tray;

use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use db::Db;
use engine::{Engine, Phase};
use models::{Config, Snapshot, Stats};

static IGNORE_BLUR_UNTIL: Mutex<Option<Instant>> = Mutex::new(None);

pub fn arm_blur_guard() {
    if let Ok(mut guard) = IGNORE_BLUR_UNTIL.lock() {
        *guard = Some(Instant::now() + Duration::from_millis(1500));
    }
}

fn blur_ignored() -> bool {
    IGNORE_BLUR_UNTIL
        .lock()
        .ok()
        .and_then(|guard| *guard)
        .map(|until| Instant::now() < until)
        .unwrap_or(false)
}

pub struct Shared {
    pub engine: Mutex<Engine>,
}

#[tauri::command]
fn get_snapshot(state: tauri::State<'_, Shared>) -> Result<Snapshot, String> {
    let engine = state.engine.lock().map_err(|e| e.to_string())?;
    Ok(engine.snapshot())
}

#[tauri::command]
fn update_config(
    config: Config,
    app: AppHandle,
    state: tauri::State<'_, Shared>,
) -> Result<Snapshot, String> {
    let launch_at_login = config.launch_at_login;
    let snapshot = {
        let mut engine = state.engine.lock().map_err(|e| e.to_string())?;
        engine.apply_config(config);
        engine.snapshot()
    };
    apply_autostart(&app, launch_at_login);
    let _ = app.emit("state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn toggle_pause(app: AppHandle, state: tauri::State<'_, Shared>) -> Result<Snapshot, String> {
    let snapshot = {
        let mut engine = state.engine.lock().map_err(|e| e.to_string())?;
        engine.toggle_pause();
        engine.snapshot()
    };
    let _ = app.emit("state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn rest_now(app: AppHandle, state: tauri::State<'_, Shared>) -> Result<Snapshot, String> {
    let snapshot = {
        let mut engine = state.engine.lock().map_err(|e| e.to_string())?;
        engine.rest_now();
        engine.snapshot()
    };
    let _ = app.emit("state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn set_presentation(
    on: bool,
    app: AppHandle,
    state: tauri::State<'_, Shared>,
) -> Result<Snapshot, String> {
    let snapshot = {
        let mut engine = state.engine.lock().map_err(|e| e.to_string())?;
        engine.set_presentation(on);
        engine.snapshot()
    };
    let _ = app.emit("state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn delay_rest(app: AppHandle, state: tauri::State<'_, Shared>) -> Result<Snapshot, String> {
    let snapshot = {
        let mut engine = state.engine.lock().map_err(|e| e.to_string())?;
        engine.delay_rest();
        engine.snapshot()
    };
    let _ = app.emit("state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn dismiss_hint(app: AppHandle, state: tauri::State<'_, Shared>) -> Result<(), String> {
    let mut engine = state.engine.lock().map_err(|e| e.to_string())?;
    engine.dismiss_hint();
    let snapshot = engine.snapshot();
    drop(engine);
    let _ = app.emit("state", &snapshot);
    Ok(())
}

#[tauri::command]
fn dismiss_display_prompt(app: AppHandle, state: tauri::State<'_, Shared>) -> Result<(), String> {
    let mut engine = state.engine.lock().map_err(|e| e.to_string())?;
    engine.dismiss_display_prompt();
    let snapshot = engine.snapshot();
    drop(engine);
    let _ = app.emit("state", &snapshot);
    Ok(())
}

#[tauri::command]
fn lock_workstation_displays(
    app: AppHandle,
    state: tauri::State<'_, Shared>,
) -> Result<Snapshot, String> {
    let snapshot = {
        let mut engine = state.engine.lock().map_err(|e| e.to_string())?;
        engine.lock_current_workstation_displays();
        engine.snapshot()
    };
    let _ = app.emit("state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn answer_meeting(
    meeting: bool,
    app: AppHandle,
    state: tauri::State<'_, Shared>,
) -> Result<Snapshot, String> {
    let snapshot = {
        let mut engine = state.engine.lock().map_err(|e| e.to_string())?;
        engine.answer_meeting(meeting);
        engine.snapshot()
    };
    let _ = app.emit("state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn get_stats(days: Option<i64>, state: tauri::State<'_, Shared>) -> Result<Stats, String> {
    let engine = state.engine.lock().map_err(|e| e.to_string())?;
    Ok(engine.stats(days.unwrap_or(7)))
}

#[tauri::command]
fn clear_data(app: AppHandle, state: tauri::State<'_, Shared>) -> Result<Snapshot, String> {
    let snapshot = {
        let mut engine = state.engine.lock().map_err(|e| e.to_string())?;
        engine.clear_data();
        engine.snapshot()
    };
    let _ = app.emit("state", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn test_notification(app: AppHandle) {
    use tauri_plugin_notification::NotificationExt;
    let _ = app
        .notification()
        .builder()
        .title("ocu-guard")
        .body("通知已开启，久坐和休息提醒会在这里出现。")
        .show();
}

#[tauri::command]
fn show_main(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        arm_blur_guard();
        let _ = app.show();
        position_main(&window);
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[tauri::command]
fn hide_main(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

#[tauri::command]
fn quit_app(app: AppHandle, state: tauri::State<'_, Shared>) -> Result<(), String> {
    let engine = state.engine.lock().map_err(|e| e.to_string())?;
    if engine.phase == Phase::Break {
        return Err("休息期间不能退出".into());
    }
    drop(engine);
    app.exit(0);
    Ok(())
}

fn position_main(window: &tauri::WebviewWindow) {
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
}

fn apply_autostart(app: &AppHandle, enabled: bool) {
    use tauri_plugin_autostart::ManagerExt;
    let autolaunch = app.autolaunch();
    let _ = if enabled {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };
}

pub fn run() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let show_requested = std::env::args().any(|arg| arg == "--show");

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            update_config,
            toggle_pause,
            rest_now,
            set_presentation,
            delay_rest,
            dismiss_hint,
            dismiss_display_prompt,
            lock_workstation_displays,
            answer_meeting,
            get_stats,
            clear_data,
            show_main,
            hide_main,
            test_notification,
            quit_app
        ])
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let dir = app.path().app_data_dir()?;
            let db = Db::open(&dir)?;
            let stored = db.load_config();
            let first_run = stored.is_none();
            let config = stored.unwrap_or_default().normalized();
            db.save_config(&config);
            apply_autostart(app.handle(), config.launch_at_login);

            let engine = Engine::new(app.handle().clone(), db, config);
            app.manage(Shared {
                engine: Mutex::new(engine),
            });
            log::info!("ocu-guard started");

            tray::setup(app.handle())?;

            if first_run || show_requested || cfg!(debug_assertions) {
                if let Some(window) = app.get_webview_window("main") {
                    arm_blur_guard();
                    let _ = app.show();
                    position_main(&window);
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }

            let handle = app.handle().clone();
            setup_shortcuts(&handle);

            std::thread::spawn(move || loop {
                let sleep_for = {
                    let state = handle.state::<Shared>();
                    let guard = state.engine.lock();
                    if let Ok(mut engine) = guard {
                        engine.tick()
                    } else {
                        Duration::from_secs(2)
                    }
                };
                std::thread::sleep(sleep_for);
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::Focused(false) = event {
                    if !blur_ignored() {
                        let _ = window.hide();
                    }
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { api, .. } = event {
                let state = app.state::<Shared>();
                let guard = state.engine.lock();
                if let Ok(engine) = guard {
                    if engine.phase == Phase::Break {
                        api.prevent_exit();
                    }
                }
            }
        });
}

fn setup_shortcuts(app: &AppHandle) {
    let manager = app.global_shortcut();
    let handle = app.clone();
    if let Err(error) = manager.on_shortcut("CommandOrControl+Shift+P", move |app, _, event| {
        if event.state == ShortcutState::Pressed {
            if let Ok(mut engine) = handle.state::<Shared>().engine.lock() {
                engine.toggle_pause();
            }
        }
        let _ = app;
    }) {
        log::warn!("register shortcut Cmd+Shift+P failed: {error}");
    }

    let handle = app.clone();
    if let Err(error) = manager.on_shortcut("CommandOrControl+Shift+D", move |app, _, event| {
        if event.state == ShortcutState::Pressed {
            if let Ok(mut engine) = handle.state::<Shared>().engine.lock() {
                let next = !engine.presentation_on();
                engine.set_presentation(next);
            }
        }
        let _ = app;
    }) {
        log::warn!("register shortcut Cmd+Shift+D failed: {error}");
    }

    let handle = app.clone();
    if let Err(error) = manager.on_shortcut("CommandOrControl+Shift+B", move |app, _, event| {
        if event.state == ShortcutState::Pressed {
            if let Ok(mut engine) = handle.state::<Shared>().engine.lock() {
                engine.rest_now();
            }
        }
        let _ = app;
    }) {
        log::warn!("register shortcut Cmd+Shift+B failed: {error}");
    }
}
