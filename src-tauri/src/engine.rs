use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::Local;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition};

use crate::db::Db;
use crate::locker;
use crate::models::{Config, DayStats, ExternalDisplayItem, Hint, Snapshot, Stats};
use crate::sensors::{is_meeting_app, matches_workstation_code, ExternalDisplayInfo, SensorHub};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Focus,
    BreakPending,
    Break,
    Paused,
    Disabled,
}

impl Phase {
    pub fn as_str(&self) -> &'static str {
        match self {
            Phase::Focus => "focus",
            Phase::BreakPending => "break_pending",
            Phase::Break => "break",
            Phase::Paused => "paused",
            Phase::Disabled => "disabled",
        }
    }
}

type StatsCache = (i64, i64, i64, i64, i64);

const TV_AUTO_PRESENTATION_SECONDS: u64 = 5;

#[derive(Debug, Default)]
struct TvPromptState {
    prompted_signature: Option<String>,
    dismissed_signature: Option<String>,
    deadline: Option<SystemTime>,
    auto_entered: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TvAction {
    None,
    ShowPrompt,
    CancelPrompt,
    AutoEnterPresentation,
    AutoExitPresentation,
}

impl TvPromptState {
    fn update(
        &mut self,
        tv_display: bool,
        tv_signature: Option<String>,
        in_presentation: bool,
        phase: Phase,
        screen_locked: bool,
        now_sys: SystemTime,
    ) -> TvAction {
        if !tv_display {
            self.prompted_signature = None;
            self.dismissed_signature = None;
            let had_deadline = self.deadline.take().is_some();
            if self.auto_entered {
                self.auto_entered = false;
                if in_presentation {
                    return TvAction::AutoExitPresentation;
                }
            }
            return if had_deadline {
                TvAction::CancelPrompt
            } else {
                TvAction::None
            };
        }

        if self.dismissed_signature != tv_signature {
            self.dismissed_signature = None;
        }
        if self.prompted_signature != tv_signature {
            self.prompted_signature = None;
            self.deadline = None;
        }

        if let Some(deadline) = self.deadline {
            if in_presentation || phase == Phase::Break {
                self.deadline = None;
                return TvAction::CancelPrompt;
            }
            if screen_locked {
                self.deadline = None;
                self.prompted_signature = None;
                return TvAction::CancelPrompt;
            }
            if now_sys >= deadline {
                self.deadline = None;
                self.auto_entered = true;
                return TvAction::AutoEnterPresentation;
            }
            return TvAction::None;
        }

        if !in_presentation
            && phase != Phase::Break
            && !screen_locked
            && self.dismissed_signature != tv_signature
            && self.prompted_signature != tv_signature
        {
            self.prompted_signature = tv_signature;
            self.deadline = Some(now_sys + Duration::from_secs(TV_AUTO_PRESENTATION_SECONDS));
            return TvAction::ShowPrompt;
        }

        TvAction::None
    }

    fn is_active(&self) -> bool {
        self.deadline.is_some()
    }

    fn remaining_seconds(&self, now_sys: SystemTime) -> u64 {
        let Some(deadline) = self.deadline else {
            return 0;
        };
        let Ok(rem) = deadline.duration_since(now_sys) else {
            return 0;
        };
        let secs = ((rem.as_millis() as u64) + 500) / 1000;
        secs.clamp(1, TV_AUTO_PRESENTATION_SECONDS)
    }

    fn on_user_set_presentation(
        &mut self,
        on: bool,
        tv_display: bool,
        tv_signature: Option<String>,
    ) {
        let was_prompting = self.deadline.take().is_some();
        if on {
            self.auto_entered = was_prompting && tv_display;
            if tv_display {
                self.prompted_signature = tv_signature;
            }
        } else {
            self.auto_entered = false;
            if tv_display {
                self.dismissed_signature = tv_signature.clone();
                self.prompted_signature = tv_signature;
            }
        }
    }

    fn on_dismiss(&mut self, tv_signature: Option<String>) {
        self.deadline = None;
        self.dismissed_signature = tv_signature.clone();
        self.prompted_signature = tv_signature;
    }
}

pub struct Engine {
    pub cfg: Config,
    pub phase: Phase,
    focus_seconds: f64,
    break_total: u64,
    break_started: Option<SystemTime>,
    pending_deadline: Option<SystemTime>,
    queued: bool,
    queued_sedentary: bool,
    pub in_meeting: bool,
    meeting_started: Option<SystemTime>,
    meeting_last_true: Option<Instant>,
    presentation_manual: bool,
    external_display: bool,
    mirroring: bool,
    external_displays: Vec<ExternalDisplayInfo>,
    workstation_display: bool,
    tv_display: bool,
    tv_name: Option<String>,
    tv_signature: Option<String>,
    tv_prompt: TvPromptState,
    meeting_prompt: bool,
    idle_seconds: f64,
    sedentary_seconds: f64,
    delay_used: u32,
    today: chrono::NaiveDate,
    hint_kind: Option<String>,
    hint_until: Option<SystemTime>,
    lock_grace: Option<SystemTime>,
    relocks: u32,
    warned: bool,
    last_frontmost: Option<String>,
    sensor: SensorHub,
    db: Db,
    app: AppHandle,
    last_tick: Instant,
    last_emit: Option<Instant>,
    last_tray: Option<Instant>,
    #[cfg(debug_assertions)]
    last_debug: Option<Instant>,
    stats_cache: StatsCache,
    stats_dirty: bool,
    menu_dirty: bool,
}

impl Engine {
    pub fn new(app: AppHandle, db: Db, cfg: Config) -> Self {
        let today = Local::now().date_naive();
        let delay_used = db.day_stats(today).delay_count.max(0) as u32;
        let cfg = cfg.normalized();
        let mut engine = Self {
            cfg,
            phase: Phase::Focus,
            focus_seconds: 0.0,
            break_total: 0,
            break_started: None,
            pending_deadline: None,
            queued: false,
            queued_sedentary: false,
            in_meeting: false,
            meeting_started: None,
            meeting_last_true: None,
            presentation_manual: false,
            external_display: false,
            mirroring: false,
            external_displays: Vec::new(),
            workstation_display: false,
            tv_display: false,
            tv_name: None,
            tv_signature: None,
            tv_prompt: TvPromptState::default(),
            meeting_prompt: false,
            idle_seconds: 0.0,
            sedentary_seconds: 0.0,
            delay_used,
            today,
            hint_kind: None,
            hint_until: None,
            lock_grace: None,
            relocks: 0,
            warned: false,
            last_frontmost: None,
            sensor: SensorHub::new(),
            db,
            app,
            last_tick: Instant::now(),
            last_emit: None,
            last_tray: None,
            #[cfg(debug_assertions)]
            last_debug: None,
            stats_cache: (0, 0, 0, 0, 0),
            stats_dirty: true,
            menu_dirty: true,
        };
        engine.refresh_stats();
        engine
    }

    pub fn tick(&mut self) -> Duration {
        let now_i = Instant::now();
        let delta = now_i
            .duration_since(self.last_tick)
            .as_secs_f64()
            .clamp(0.0, 5.0);
        self.last_tick = now_i;
        let now_sys = SystemTime::now();

        let today = Local::now().date_naive();
        if today != self.today {
            self.today = today;
            self.delay_used = 0;
            self.stats_dirty = true;
        }

        let cfg = self.cfg.clone();
        let check_media = matches!(self.phase, Phase::Focus | Phase::BreakPending);
        let reading = self.sensor.sample(&cfg, now_i, check_media);
        self.idle_seconds = reading.idle_seconds;
        self.external_display = reading.external_display;
        self.mirroring = reading.mirroring;
        self.external_displays = reading.external_displays.clone();
        self.workstation_display = !reading.external_displays.is_empty()
            && reading
                .external_displays
                .iter()
                .all(|d| matches_workstation_code(&d.code, &cfg.workstation_display_codes));
        if let Some(tv) = select_single_tv(&reading.external_displays, &cfg.workstation_display_codes) {
            self.tv_display = true;
            self.tv_name = Some(tv.name.clone());
            self.tv_signature = Some(format!("{}:{}", tv.code, tv.name));
        } else {
            self.tv_display = false;
            self.tv_name = None;
            self.tv_signature = None;
        }
        self.last_frontmost = reading.frontmost_bundle.clone();

        let media = reading.mic_active || reading.camera_active;
        let app_front = reading
            .frontmost_bundle
            .as_ref()
            .map(|b| is_meeting_app(&cfg, b))
            .unwrap_or(false);
        let app_running = reading.meeting_app_running;
        let remembered = self
            .last_frontmost
            .as_ref()
            .and_then(|b| self.db.app_decision(b))
            .or_else(|| self.db.app_decision("__generic__"));
        let uncertain = media && !app_running && !app_front;
        let meeting_raw = if uncertain {
            remembered.unwrap_or(true)
        } else {
            media || (app_front && reading.meeting_app_seconds >= 45.0)
        };

        self.meeting_prompt = false;
        if uncertain && remembered.is_none() {
            self.meeting_prompt = true;
        }

        if meeting_raw {
            self.meeting_last_true = Some(now_i);
        }
        let in_meeting = self
            .meeting_last_true
            .map(|t| now_i.duration_since(t) <= Duration::from_secs(6))
            .unwrap_or(false);

        if in_meeting != self.in_meeting {
            self.in_meeting = in_meeting;
            if in_meeting {
                self.meeting_started = Some(now_sys);
                log::info!("meeting detected");
            } else if let Some(started) = self.meeting_started.take() {
                let seconds = now_sys
                    .duration_since(started)
                    .unwrap_or_default()
                    .as_secs() as i64;
                log::info!("meeting ended after {} seconds", seconds);
                self.db
                    .insert_event("meeting", Some(json!({ "seconds": seconds }).to_string()));
                self.stats_dirty = true;
            }
            self.menu_dirty = true;
        }

        #[cfg(debug_assertions)]
        if self
            .last_debug
            .map(|t| now_i.duration_since(t) >= Duration::from_secs(30))
            .unwrap_or(true)
        {
            self.last_debug = Some(now_i);
            log::info!(
                "sensors: frontmost={:?} mic={} camera={} output={} idle={:.0}s displays={} ext={}({}) workstation={} mirror={} tv={}({:?}) meeting={}",
                reading.frontmost_bundle,
                reading.mic_active,
                reading.camera_active,
                reading.audio_output_active,
                reading.idle_seconds,
                reading.display_count,
                reading.external_display,
                reading.external_displays.len(),
                self.workstation_display,
                reading.mirroring,
                self.tv_display,
                self.tv_name,
                in_meeting
            );
        }

        let tv_action = self.tv_prompt.update(
            self.tv_display,
            self.tv_signature.clone(),
            self.presentation_manual,
            self.phase,
            reading.screen_locked,
            now_sys,
        );
        match tv_action {
            TvAction::ShowPrompt => {
                self.show_hint("tv_display");
                self.menu_dirty = true;
                self.last_emit = None;
                log::info!(
                    "single external TV detected ({:?}), 5s countdown started",
                    self.tv_name
                );
            }
            TvAction::CancelPrompt => {
                if self.hint_kind.as_deref() == Some("tv_display") {
                    self.hide_hint();
                }
                self.menu_dirty = true;
                self.last_emit = None;
            }
            TvAction::AutoEnterPresentation => {
                self.presentation_manual = true;
                self.hide_hint();
                self.db.insert_event(
                    "presentation_start",
                    Some(json!({ "source": "tv_auto", "tv": self.tv_name }).to_string()),
                );
                self.menu_dirty = true;
                self.last_emit = None;
                let tv_suffix = self
                    .tv_name
                    .as_deref()
                    .map(|n| format!("（{}）", n))
                    .unwrap_or_default();
                log::info!("auto-entered presentation mode for TV {:?}", self.tv_name);
                self.notify(
                    "已自动进入演示模式",
                    &format!(
                        "检测到外接电视{}，到点只显示角落轻提示，不强制锁屏。",
                        tv_suffix
                    ),
                );
            }
            TvAction::AutoExitPresentation => {
                self.presentation_manual = false;
                self.hide_hint();
                self.db.insert_event(
                    "presentation_end",
                    Some(json!({ "reason": "tv_disconnected" }).to_string()),
                );
                self.menu_dirty = true;
                self.last_emit = None;
                log::info!("external TV disconnected or workstation restored, auto-exited presentation mode");
                self.notify("已自动退出演示模式", "已恢复正常休息保护。");
            }
            TvAction::None => {}
        }

        match self.phase {
            Phase::Paused | Phase::Disabled => {}
            Phase::Focus => self.tick_focus(
                &cfg,
                delta,
                now_sys,
                reading.audio_output_active,
                reading.screen_locked,
            ),
            Phase::BreakPending => self.tick_pending(now_sys),
            Phase::Break => self.tick_break(now_sys, reading.screen_locked),
        }

        if self.meeting_prompt
            && self.hint_kind.is_none()
            && self.phase != Phase::Break
            && !self.presentation_manual
        {
            self.show_hint("confirm_meeting");
        }

        if let Some(until) = self.hint_until {
            if now_sys >= until {
                self.hide_hint();
            }
        }

        self.refresh_stats();
        let visible = self.window_visible();
        let emit_due = self
            .last_emit
            .map(|t| now_i.duration_since(t) >= Duration::from_millis(900))
            .unwrap_or(true);
        let force = self.menu_dirty;
        let tray_due = self
            .last_tray
            .map(|t| now_i.duration_since(t) >= Duration::from_secs(15))
            .unwrap_or(true);

        if (visible && emit_due) || force || tray_due {
            let snap = self.snapshot();
            if visible && emit_due {
                let _ = self.app.emit("state", &snap);
                self.last_emit = Some(now_i);
            }
            if force || tray_due {
                crate::tray::refresh(&self.app, &snap, force);
                self.last_tray = Some(now_i);
                self.menu_dirty = false;
            }
        }

        let near_break = self.phase == Phase::Focus
            && !self.queued
            && (self.cfg.work_minutes as f64 * 60.0 - self.focus_seconds) <= 90.0;
        if visible
            || self.tv_prompt.is_active()
            || matches!(self.phase, Phase::Break | Phase::BreakPending)
            || near_break
        {
            Duration::from_secs(1)
        } else if reading.screen_locked {
            Duration::from_secs(3)
        } else {
            Duration::from_secs(2)
        }
    }

    fn tick_focus(
        &mut self,
        cfg: &Config,
        delta: f64,
        now_sys: SystemTime,
        audio_output: bool,
        screen_locked: bool,
    ) {
        let work_seconds = cfg.work_minutes as f64 * 60.0;

        if self.queued {
            if !self.in_meeting && !self.presentation_manual {
                self.phase = Phase::BreakPending;
                self.pending_deadline = Some(now_sys + Duration::from_secs(180));
                self.hide_hint();
                self.notify("会议已结束", "3 分钟后开始强制休息。");
                self.menu_dirty = true;
            }
            return;
        }

        let passive_active = !screen_locked
            && (self.in_meeting
                || self.presentation_manual
                || (audio_output && self.idle_seconds < 1800.0));

        if !passive_active && self.idle_seconds >= cfg.idle_reset_seconds as f64 {
            if self.focus_seconds > 0.0 {
                self.focus_seconds = 0.0;
                self.sedentary_seconds = 0.0;
                self.warned = false;
                self.db.insert_event("idle_reset", None);
                self.menu_dirty = true;
            }
        } else if passive_active
            || (!screen_locked && self.idle_seconds < cfg.idle_pause_seconds as f64)
        {
            self.focus_seconds = (self.focus_seconds + delta).min(work_seconds + 1.0);
            self.sedentary_seconds += delta;
        }

        let remaining = work_seconds - self.focus_seconds;
        if !self.warned
            && remaining <= 60.0
            && remaining > 0.0
            && !self.in_meeting
            && !self.presentation_manual
        {
            self.warned = true;
            self.notify(
                "1 分钟后锁屏休息",
                "可在菜单栏面板点“延迟 5 分钟”（每天 1 次）。",
            );
        }

        if self.focus_seconds >= work_seconds {
            if self.presentation_manual {
                self.queued = true;
                self.show_hint("presentation");
            } else if self.in_meeting {
                self.queued = true;
                self.show_hint("meeting");
                self.notify("会议中，休息已排队", "会议结束后 3 分钟自动锁屏休息。");
            } else {
                self.start_break(now_sys);
            }
        }

        if self.sedentary_seconds >= cfg.sedentary_minutes as f64 * 60.0 {
            if self.in_meeting || self.presentation_manual {
                self.queued_sedentary = true;
            } else {
                self.alert_sedentary(cfg);
            }
        }
        if self.queued_sedentary && !self.in_meeting && !self.presentation_manual {
            self.queued_sedentary = false;
            self.alert_sedentary(cfg);
        }
    }

    fn tick_pending(&mut self, now_sys: SystemTime) {
        if self.in_meeting || self.presentation_manual {
            self.phase = Phase::Focus;
            self.pending_deadline = None;
            self.queued = true;
            if self.presentation_manual {
                self.show_hint("presentation");
            } else {
                self.show_hint("meeting");
            }
            self.menu_dirty = true;
            return;
        }
        if let Some(deadline) = self.pending_deadline {
            if now_sys >= deadline {
                self.start_break(now_sys);
            }
        }
    }

    fn tick_break(&mut self, now_sys: SystemTime, screen_locked: bool) {
        let Some(started) = self.break_started else {
            return;
        };
        let elapsed = now_sys
            .duration_since(started)
            .unwrap_or_default()
            .as_secs();
        if elapsed >= self.break_total {
            self.complete_break(now_sys);
            return;
        }

        if screen_locked {
            return;
        }

        if escape_threshold_reached(self.relocks, self.cfg.unlock_release_count) {
            self.release_break_early();
            return;
        }

        let grace_over = self.lock_grace.map(|g| now_sys >= g).unwrap_or(true);
        if grace_over && locker::lock_screen() {
            self.relocks += 1;
            self.lock_grace = Some(now_sys + Duration::from_secs(4));
        }
    }

    fn start_break(&mut self, now_sys: SystemTime) {
        let focus = self.focus_seconds.max(0.0) as i64;
        if focus >= 30 {
            let end = to_unix(now_sys);
            self.db
                .insert_session(end - focus, end, "focus", focus, true, None);
        }
        self.phase = Phase::Break;
        self.break_started = Some(now_sys);
        self.break_total = self.cfg.break_minutes as u64 * 60;
        self.queued = false;
        self.pending_deadline = None;
        self.warned = false;
        self.relocks = 0;
        self.lock_grace = Some(now_sys + Duration::from_secs(4));
        self.hide_hint();
        self.db.insert_event("break_start", None);
        self.stats_dirty = true;
        self.menu_dirty = true;
        log::info!("break started for {} minutes", self.cfg.break_minutes);
        if !locker::lock_screen() {
            self.notify(
                "无法自动锁屏",
                "请允许 ocu-guard 控制屏幕，或手动按 Control+Command+Q。",
            );
        }
    }

    fn complete_break(&mut self, now_sys: SystemTime) {
        let started = self.break_started.take().unwrap_or(now_sys);
        let seconds = now_sys
            .duration_since(started)
            .unwrap_or_default()
            .as_secs() as i64;
        self.db.insert_session(
            to_unix(started),
            to_unix(now_sys),
            "break",
            seconds.max(self.break_total as i64),
            true,
            None,
        );
        self.phase = Phase::Focus;
        self.focus_seconds = 0.0;
        self.sedentary_seconds = 0.0;
        self.queued = false;
        self.queued_sedentary = false;
        self.relocks = 0;
        self.warned = false;
        self.stats_dirty = true;
        self.menu_dirty = true;
        log::info!("break completed");
        self.notify(
            "休息结束",
            &format!("已休息 {} 分钟，继续专注。", self.cfg.break_minutes),
        );
    }

    fn alert_sedentary(&mut self, cfg: &Config) {
        self.sedentary_seconds = 0.0;
        self.db.insert_event("sedentary", None);
        self.stats_dirty = true;
        self.notify(
            "久坐提醒",
            &format!(
                "已连续使用 {} 分钟，起来活动 2 分钟吧。",
                cfg.sedentary_minutes
            ),
        );
    }

    pub fn toggle_pause(&mut self) {
        match self.phase {
            Phase::Break => {
                self.notify("休息中", "休息期间不能暂停，等休息结束。");
                return;
            }
            Phase::Paused | Phase::Disabled => {
                self.phase = Phase::Focus;
                self.last_tick = Instant::now();
                self.notify("已恢复", "专注计时继续。");
            }
            _ => {
                self.phase = Phase::Paused;
                self.notify("已暂停", "计时已暂停，不会触发强制休息。");
            }
        }
        self.menu_dirty = true;
    }

    pub fn rest_now(&mut self) {
        if self.phase != Phase::Break {
            self.start_break(SystemTime::now());
        }
    }

    fn release_break_early(&mut self) {
        if self.phase != Phase::Break {
            return;
        }
        let now = SystemTime::now();
        let started = self.break_started.take().unwrap_or(now);
        let seconds = now.duration_since(started).unwrap_or_default().as_secs() as i64;
        self.db.insert_session(
            to_unix(started),
            to_unix(now),
            "break",
            seconds.max(0),
            false,
            Some(json!({ "released": true }).to_string()),
        );
        self.db.insert_event("break_released", None);
        self.phase = Phase::Focus;
        self.focus_seconds = 0.0;
        self.sedentary_seconds = 0.0;
        self.queued = false;
        self.queued_sedentary = false;
        self.relocks = 0;
        self.warned = false;
        self.hide_hint();
        self.stats_dirty = true;
        self.menu_dirty = true;
        log::info!(
            "break released after {} consecutive unlocks",
            self.cfg.unlock_release_count
        );
        self.notify(
            "已解除本次强制休息",
            &format!(
                "连续解锁 {} 次，本次休息记为未完成，下一轮将重新计时。",
                self.cfg.unlock_release_count
            ),
        );
    }

    pub fn set_presentation(&mut self, on: bool) {
        self.tv_prompt
            .on_user_set_presentation(on, self.tv_display, self.tv_signature.clone());
        self.presentation_manual = on;
        self.hide_hint();
        self.db.insert_event(
            if on {
                "presentation_start"
            } else {
                "presentation_end"
            },
            None,
        );
        self.menu_dirty = true;
        if on {
            self.notify("演示模式已开启", "到点只显示角落轻提示，不强制锁屏。");
        } else {
            self.notify("演示模式已关闭", "恢复正常强制休息。");
        }
    }

    pub fn dismiss_display_prompt(&mut self) {
        self.tv_prompt.on_dismiss(self.tv_signature.clone());
        if matches!(
            self.hint_kind.as_deref(),
            Some("display") | Some("tv_display")
        ) {
            self.hide_hint();
        }
    }

    pub fn lock_current_workstation_displays(&mut self) {
        let codes: Vec<String> = self
            .external_displays
            .iter()
            .map(|d| d.code.clone())
            .collect();
        if codes.is_empty() {
            return;
        }
        let mut next = self.cfg.clone();
        next.workstation_display_codes = codes;
        self.apply_config(next);
        self.workstation_display = true;
        self.tv_display = false;
        self.tv_name = None;
        self.tv_signature = None;
        self.tv_prompt.on_dismiss(None);
        if self.hint_kind.as_deref() == Some("tv_display") {
            self.hide_hint();
        }
        self.menu_dirty = true;
    }

    pub fn dismiss_hint(&mut self) {
        self.hide_hint();
    }

    pub fn answer_meeting(&mut self, meeting: bool) {
        let bundle = self
            .last_frontmost
            .clone()
            .unwrap_or_else(|| "__generic__".to_string());
        self.db.set_app_decision(&bundle, meeting);
        self.db.set_app_decision("__generic__", meeting);
        self.meeting_prompt = false;
        if meeting {
            self.meeting_last_true = Some(Instant::now());
        }
        self.hide_hint();
        self.menu_dirty = true;
    }

    pub fn delay_rest(&mut self) {
        if self.phase != Phase::Focus || self.queued {
            return;
        }
        if self.delay_used >= self.cfg.delay_quota {
            self.notify("没有延迟额度", "今天的延迟次数已用完。");
            return;
        }
        let work = self.cfg.work_minutes as f64 * 60.0;
        let delay = self.cfg.delay_minutes as f64 * 60.0;
        self.focus_seconds = (work - delay).max(0.0);
        self.delay_used += 1;
        self.warned = false;
        self.db.insert_event("delay", None);
        self.stats_dirty = true;
        self.menu_dirty = true;
        self.notify(
            "已延迟一次",
            &format!("{} 分钟后仍会锁屏休息。", self.cfg.delay_minutes),
        );
    }

    pub fn apply_config(&mut self, cfg: Config) {
        let cfg = cfg.normalized();
        let work = cfg.work_minutes as f64 * 60.0;
        if self.focus_seconds > work {
            self.focus_seconds = work;
        }
        self.db.save_config(&cfg);
        self.cfg = cfg;
        self.menu_dirty = true;
    }

    pub fn stats(&self, days: i64) -> Stats {
        let days = days.clamp(1, 400);
        let today = Local::now().date_naive();
        let list: Vec<DayStats> = self.db.range_stats(today, days);
        let today_stats = list
            .last()
            .cloned()
            .unwrap_or_else(|| self.db.day_stats(today));
        let mut total_focus = 0;
        let mut total_breaks = 0;
        let mut total_meeting = 0;
        for ds in &list {
            total_focus += ds.focus_seconds;
            total_breaks += ds.break_count;
            total_meeting += ds.meeting_seconds;
        }
        Stats {
            today: today_stats,
            days: list,
            total_focus_seconds: total_focus,
            total_break_count: total_breaks,
            total_meeting_seconds: total_meeting,
        }
    }

    pub fn clear_data(&mut self) {
        self.db.clear_all();
        self.delay_used = 0;
        self.stats_dirty = true;
        self.refresh_stats();
    }

    pub fn presentation_on(&self) -> bool {
        self.presentation_manual
    }

    fn refresh_stats(&mut self) {
        if !self.stats_dirty {
            return;
        }
        let d = self.db.day_stats(self.today);
        self.stats_cache = (
            d.focus_seconds,
            d.break_seconds,
            d.break_count,
            d.meeting_seconds,
            d.delay_count,
        );
        self.stats_dirty = false;
    }

    fn window_visible(&self) -> bool {
        ["main", "hint"].iter().any(|label| {
            self.app
                .get_webview_window(label)
                .and_then(|w| w.is_visible().ok())
                .unwrap_or(false)
        })
    }

    pub fn snapshot(&self) -> Snapshot {
        let now_sys = SystemTime::now();
        let work_seconds = self.cfg.work_minutes as u64 * 60;
        let (break_remaining, pending_remaining) = if self.phase == Phase::Break {
            let elapsed = self
                .break_started
                .and_then(|s| now_sys.duration_since(s).ok())
                .unwrap_or_default()
                .as_secs();
            (self.break_total.saturating_sub(elapsed), 0)
        } else if self.phase == Phase::BreakPending {
            let remaining = self
                .pending_deadline
                .and_then(|d| d.duration_since(now_sys).ok())
                .unwrap_or_default()
                .as_secs();
            (0, remaining)
        } else {
            (0, 0)
        };
        let tv_prompt_remaining = self.tv_prompt.remaining_seconds(now_sys);

        Snapshot {
            phase: self.phase.as_str().to_string(),
            status_text: self.status_text(),
            focus_seconds: self.focus_seconds as u64,
            work_seconds,
            break_remaining,
            break_total: self.break_total,
            pending_remaining,
            queued: self.queued || self.phase == Phase::BreakPending,
            in_meeting: self.in_meeting,
            in_presentation: self.presentation_manual,
            external_display: self.external_display,
            mirroring: self.mirroring,
            workstation_display: self.workstation_display,
            external_displays: self
                .external_displays
                .iter()
                .map(|d| ExternalDisplayItem {
                    name: d.name.clone(),
                    code: d.code.clone(),
                    is_tv: d.is_tv,
                    is_workstation: matches_workstation_code(
                        &d.code,
                        &self.cfg.workstation_display_codes,
                    ),
                })
                .collect(),
            tv_display: self.tv_display,
            tv_name: self.tv_name.clone(),
            tv_prompt_remaining,
            meeting_prompt: self.meeting_prompt,
            display_prompt: false,
            idle_seconds: self.idle_seconds as u64,
            sedentary_seconds: self.sedentary_seconds as u64,
            delay_left: self.cfg.delay_quota.saturating_sub(self.delay_used),
            hint: self
                .hint_kind
                .as_deref()
                .map(|kind| self.build_hint(kind, now_sys)),
            today_focus_seconds: self.stats_cache.0
                + if self.phase == Phase::Break {
                    0
                } else {
                    self.focus_seconds as i64
                },
            today_break_seconds: self.stats_cache.1,
            today_break_count: self.stats_cache.2,
            today_meeting_seconds: self.stats_cache.3,
            today_delay_count: self.stats_cache.4,
            config: self.cfg.clone(),
            version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }

    fn status_text(&self) -> String {
        match self.phase {
            Phase::Break => "休息中".into(),
            Phase::BreakPending => "即将开始休息".into(),
            Phase::Paused => "已暂停".into(),
            Phase::Disabled => "已停用".into(),
            Phase::Focus => {
                if self.queued && self.presentation_manual {
                    "演示中 · 休息已排队".into()
                } else if self.queued && self.in_meeting {
                    "会议中 · 休息已排队".into()
                } else if self.in_meeting {
                    "会议中".into()
                } else if self.presentation_manual {
                    "演示中".into()
                } else if self.idle_seconds >= self.cfg.idle_reset_seconds as f64 {
                    "已离开 · 计时重置".into()
                } else if self.idle_seconds >= self.cfg.idle_pause_seconds as f64 {
                    "空闲 · 计时暂停".into()
                } else {
                    "专注中".into()
                }
            }
        }
    }

    fn build_hint(&self, kind: &str, now_sys: SystemTime) -> Hint {
        if kind == "tv_display" {
            let remaining = self.tv_prompt.remaining_seconds(now_sys).max(1);
            let title = match self.tv_name.as_deref().filter(|n| !n.trim().is_empty()) {
                Some(name) if name != "外接电视" => format!("检测到外接电视 · {name}"),
                _ => "检测到外接电视".to_string(),
            };
            return Hint {
                kind: kind.to_string(),
                title,
                body: format!("{remaining} 秒后将自动进入演示模式，到点不强制锁屏。"),
                countdown_seconds: Some(remaining),
                countdown_total: Some(TV_AUTO_PRESENTATION_SECONDS),
            };
        }
        Hint {
            kind: kind.to_string(),
            title: hint_title(kind).to_string(),
            body: hint_body(kind, &self.cfg).to_string(),
            countdown_seconds: None,
            countdown_total: None,
        }
    }

    fn show_hint(&mut self, kind: &str) {
        self.hint_kind = Some(kind.to_string());
        self.hint_until = match kind {
            "tv_display" => None,
            "presentation" => Some(SystemTime::now() + Duration::from_secs(15)),
            "display" => Some(SystemTime::now() + Duration::from_secs(25)),
            "meeting" => Some(SystemTime::now() + Duration::from_secs(20)),
            _ => Some(SystemTime::now() + Duration::from_secs(600)),
        };
        let hint = self.build_hint(kind, SystemTime::now());
        let _ = self.app.emit("hint", &hint);
        self.show_hint_window(kind);
    }

    fn show_hint_window(&self, kind: &str) {
        let Some(window) = self.app.get_webview_window("hint") else {
            return;
        };
        if let Ok(Some(monitor)) = window.primary_monitor() {
            let scale = monitor.scale_factor();
            let mpos = monitor.position();
            let msize = monitor.size();
            let wsize = window
                .outer_size()
                .unwrap_or(tauri::PhysicalSize::new(396, 184));
            let (x, y) = match kind {
                "presentation" => (
                    mpos.x + msize.width as i32 - wsize.width as i32 - (24.0 * scale) as i32,
                    mpos.y + msize.height as i32 - wsize.height as i32 - (64.0 * scale) as i32,
                ),
                "meeting" => (
                    mpos.x + (msize.width as i32 - wsize.width as i32) / 2,
                    mpos.y + (msize.height as f64 * 0.18) as i32,
                ),
                _ => (
                    mpos.x + (msize.width as i32 - wsize.width as i32) / 2,
                    mpos.y + (msize.height as f64 * 0.16) as i32,
                ),
            };
            let _ = window.set_position(PhysicalPosition::new(x.max(0), y.max(0)));
        }
        let _ = window.show();
    }

    fn hide_hint(&mut self) {
        self.hint_kind = None;
        self.hint_until = None;
        if let Some(window) = self.app.get_webview_window("hint") {
            let _ = window.hide();
        }
    }

    fn notify(&self, title: &str, body: &str) {
        if !self.cfg.notifications_enabled {
            return;
        }
        use tauri_plugin_notification::NotificationExt;
        let _ = self
            .app
            .notification()
            .builder()
            .title(title)
            .body(body)
            .show();
    }
}

fn hint_title(kind: &str) -> &'static str {
    match kind {
        "presentation" => "演示中 · 休息已排队",
        "meeting" => "会议中 · 休息已排队",
        "confirm_meeting" => "你现在在会议中吗？",
        "display" => "检测到外接显示器",
        _ => "ocu-guard",
    }
}

fn hint_body(kind: &str, cfg: &Config) -> String {
    match kind {
        "presentation" => format!(
            "专注已满 {} 分钟。演示结束后 3 分钟开始休息，不会打断你。",
            cfg.work_minutes
        ),
        "meeting" => format!(
            "专注已满 {} 分钟。会议结束后 3 分钟自动锁屏休息。",
            cfg.work_minutes
        ),
        "confirm_meeting" => "检测到麦克风或摄像头正在被使用，但不是已知会议 App。".into(),
        "display" => "如果正在演示，切换到演示模式后到点不会强制锁屏。".into(),
        _ => String::new(),
    }
}

fn select_single_tv<'a>(
    displays: &'a [ExternalDisplayInfo],
    workstation_codes: &[String],
) -> Option<&'a ExternalDisplayInfo> {
    if displays.len() != 1 {
        return None;
    }
    let only = &displays[0];
    if only.is_tv && !matches_workstation_code(&only.code, workstation_codes) {
        Some(only)
    } else {
        None
    }
}

fn escape_threshold_reached(relocks: u32, threshold: u32) -> bool {
    // relocks == 0 说明尚未成功锁屏过一次，不存在"解锁"行为，不得解除
    threshold > 0 && relocks > 0 && relocks + 1 >= threshold
}

fn to_unix(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64
}

#[cfg(test)]
mod tests {
    use super::{
        escape_threshold_reached, select_single_tv, Phase, TvAction, TvPromptState,
        TV_AUTO_PRESENTATION_SECONDS,
    };
    use crate::sensors::ExternalDisplayInfo;
    use std::time::{Duration, SystemTime};

    #[test]
    fn zero_threshold_never_releases() {
        assert!(!escape_threshold_reached(0, 0));
        assert!(!escape_threshold_reached(5, 0));
    }

    #[test]
    fn threshold_one_releases_on_first_actual_unlock() {
        // 未成功锁屏过（relocks=0）不算解锁，不得解除
        assert!(!escape_threshold_reached(0, 1));
        assert!(escape_threshold_reached(1, 1));
    }

    #[test]
    fn threshold_three_keeps_old_behavior() {
        assert!(!escape_threshold_reached(0, 3));
        assert!(!escape_threshold_reached(1, 3));
        assert!(escape_threshold_reached(2, 3));
        assert!(escape_threshold_reached(3, 3));
    }

    #[test]
    fn tv_connect_prompts_and_auto_enters_after_5s() {
        let mut state = TvPromptState::default();
        let t0 = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
        let sig = Some("2:1234:5678:SONY TV".to_string());

        // TV connects -> shows prompt with 5s countdown
        assert_eq!(
            state.update(true, sig.clone(), false, Phase::Focus, false, t0),
            TvAction::ShowPrompt
        );
        assert_eq!(state.remaining_seconds(t0), TV_AUTO_PRESENTATION_SECONDS);

        // At +2s -> still counting down (3s remaining)
        let t2 = t0 + Duration::from_secs(2);
        assert_eq!(
            state.update(true, sig.clone(), false, Phase::Focus, false, t2),
            TvAction::None
        );
        assert_eq!(state.remaining_seconds(t2), 3);

        // At +5s -> auto-enters presentation mode
        let t5 = t0 + Duration::from_secs(5);
        assert_eq!(
            state.update(true, sig.clone(), false, Phase::Focus, false, t5),
            TvAction::AutoEnterPresentation
        );
        assert_eq!(state.remaining_seconds(t5), 0);

        // Disconnecting the TV later auto-exits presentation mode
        let t10 = t0 + Duration::from_secs(10);
        assert_eq!(
            state.update(false, None, true, Phase::Focus, false, t10),
            TvAction::AutoExitPresentation
        );
    }

    #[test]
    fn tv_dismiss_cancels_countdown_and_does_not_retrigger_same_tv() {
        let mut state = TvPromptState::default();
        let t0 = SystemTime::UNIX_EPOCH + Duration::from_secs(2000);
        let sig = Some("2:1234:5678:LG TV".to_string());

        assert_eq!(
            state.update(true, sig.clone(), false, Phase::Focus, false, t0),
            TvAction::ShowPrompt
        );
        state.on_dismiss(sig.clone());
        assert_eq!(state.remaining_seconds(t0), 0);

        // Stays dismissed for same TV even after 10 seconds
        assert_eq!(
            state.update(
                true,
                sig.clone(),
                false,
                Phase::Focus,
                false,
                t0 + Duration::from_secs(10)
            ),
            TvAction::None
        );

        // Disconnecting and reconnecting triggers prompt again
        assert_eq!(
            state.update(
                false,
                None,
                false,
                Phase::Focus,
                false,
                t0 + Duration::from_secs(12)
            ),
            TvAction::None
        );
        assert_eq!(
            state.update(
                true,
                sig,
                false,
                Phase::Focus,
                false,
                t0 + Duration::from_secs(15)
            ),
            TvAction::ShowPrompt
        );
    }

    #[test]
    fn tv_waits_for_unlock_and_break_completion() {
        let mut state = TvPromptState::default();
        let t0 = SystemTime::UNIX_EPOCH + Duration::from_secs(3000);
        let sig = Some("3:abcd:ef01:MiTV".to_string());

        // Screen locked -> does not start countdown yet
        assert_eq!(
            state.update(true, sig.clone(), false, Phase::Focus, true, t0),
            TvAction::None
        );
        // Break phase -> does not interrupt forced break
        assert_eq!(
            state.update(true, sig.clone(), false, Phase::Break, false, t0),
            TvAction::None
        );
        // Back to unlocked Focus -> now triggers prompt
        assert_eq!(
            state.update(true, sig, false, Phase::Focus, false, t0),
            TvAction::ShowPrompt
        );
    }

    #[test]
    fn manual_presentation_not_auto_exited_on_tv_disconnect() {
        let mut state = TvPromptState::default();
        let t0 = SystemTime::UNIX_EPOCH + Duration::from_secs(4000);

        // User enabled presentation mode manually without a TV
        state.on_user_set_presentation(true, false, None);
        let sig = Some("2:1234:5678:Hisense".to_string());
        // TV connects while already in manual presentation mode -> no prompt
        assert_eq!(
            state.update(true, sig, true, Phase::Focus, false, t0),
            TvAction::None
        );
        // TV disconnects -> manual presentation mode stays on
        assert_eq!(
            state.update(false, None, true, Phase::Focus, false, t0 + Duration::from_secs(5)),
            TvAction::None
        );
    }

    #[test]
    fn single_tv_rule_and_workstation_lock() {
        let locked = vec!["05e3:2401:38".into(), "05e3:2401:111".into()];
        let desk1 = ExternalDisplayInfo {
            display_id: 2,
            name: "24T1W1G5".into(),
            code: "05e3:2401:38".into(),
            is_tv: false,
        };
        let desk2 = ExternalDisplayInfo {
            display_id: 3,
            name: "24T1W1G5".into(),
            code: "05e3:2401:111".into(),
            is_tv: false,
        };
        let tv = ExternalDisplayInfo {
            display_id: 4,
            name: "SONY TV".into(),
            code: "4d99:1001:42".into(),
            is_tv: true,
        };
        let non_tv = ExternalDisplayInfo {
            display_id: 5,
            name: "DELL U2723QE".into(),
            code: "10ac:4123:77".into(),
            is_tv: false,
        };

        // No external displays -> None
        assert!(select_single_tv(&[], &locked).is_none());
        // Single non-TV external display -> None
        assert!(select_single_tv(&[non_tv], &locked).is_none());
        // Two workstation displays -> None
        assert!(select_single_tv(&[desk1.clone(), desk2], &locked).is_none());
        // Two external displays even if one is a TV -> None (must be single external display)
        assert!(select_single_tv(&[desk1.clone(), tv.clone()], &locked).is_none());
        // Single unlocked TV -> Some(tv)
        assert_eq!(
            select_single_tv(std::slice::from_ref(&tv), &locked).map(|d| d.code.as_str()),
            Some("4d99:1001:42")
        );
        // Single display whose code is locked as workstation -> None even if flagged TV
        let locked_tv = ExternalDisplayInfo {
            is_tv: true,
            ..desk1
        };
        assert!(select_single_tv(&[locked_tv], &locked).is_none());
    }
}
