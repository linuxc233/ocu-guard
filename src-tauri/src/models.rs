use serde::{Deserialize, Serialize};

fn default_unlock_release_count() -> u32 {
    3
}

fn default_workstation_display_codes() -> Vec<String> {
    Vec::new()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub work_minutes: u32,
    pub break_minutes: u32,
    pub delay_minutes: u32,
    pub delay_quota: u32,
    #[serde(default = "default_unlock_release_count")]
    pub unlock_release_count: u32,
    pub idle_pause_seconds: u32,
    pub idle_reset_seconds: u32,
    pub sedentary_minutes: u32,
    pub meeting_apps: Vec<String>,
    #[serde(default = "default_workstation_display_codes")]
    pub workstation_display_codes: Vec<String>,
    pub detect_camera: bool,
    pub launch_at_login: bool,
    pub show_menu_bar_time: bool,
    pub notifications_enabled: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            work_minutes: 40,
            break_minutes: 3,
            delay_minutes: 5,
            delay_quota: 1,
            unlock_release_count: 3,
            idle_pause_seconds: 60,
            idle_reset_seconds: 300,
            sedentary_minutes: 60,
            meeting_apps: vec![
                "us.zoom.xos".into(),
                "com.microsoft.teams2".into(),
                "com.microsoft.teams".into(),
                "com.tencent.meeting".into(),
                "com.tencent.meeting.mac".into(),
                "com.bytedance.feishu".into(),
                "com.alibaba.DingTalkMac".into(),
                "com.tencent.xinWeChat".into(),
            ],
            workstation_display_codes: default_workstation_display_codes(),
            detect_camera: true,
            launch_at_login: false,
            show_menu_bar_time: true,
            notifications_enabled: true,
        }
    }
}

impl Config {
    pub fn normalized(mut self) -> Self {
        self.work_minutes = self.work_minutes.clamp(1, 240);
        self.break_minutes = self.break_minutes.clamp(1, 120);
        self.delay_minutes = self.delay_minutes.clamp(1, 60);
        self.delay_quota = self.delay_quota.min(10);
        self.unlock_release_count = self.unlock_release_count.clamp(0, 10);
        self.idle_pause_seconds = self.idle_pause_seconds.clamp(10, 3600);
        self.idle_reset_seconds = self
            .idle_reset_seconds
            .clamp(self.idle_pause_seconds.max(30), 7200);
        self.sedentary_minutes = self.sedentary_minutes.clamp(1, 600);
        let mut apps = Vec::new();
        for entry in self.meeting_apps {
            let clean = entry.trim().to_string();
            if !clean.is_empty()
                && clean.len() <= 128
                && clean.chars().all(|c| !c.is_control())
                && !apps.contains(&clean)
            {
                apps.push(clean);
                if apps.len() >= 64 {
                    break;
                }
            }
        }
        self.meeting_apps = apps;
        let mut codes = Vec::new();
        for entry in self.workstation_display_codes {
            let clean = entry.trim().to_ascii_lowercase();
            if !clean.is_empty()
                && clean.len() <= 64
                && clean
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '-' | '_'))
                && !codes.contains(&clean)
            {
                codes.push(clean);
                if codes.len() >= 32 {
                    break;
                }
            }
        }
        self.workstation_display_codes = codes;
        self
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ExternalDisplayItem {
    pub name: String,
    pub code: String,
    pub is_tv: bool,
    pub is_workstation: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Hint {
    pub kind: String,
    pub title: String,
    pub body: String,
    pub countdown_seconds: Option<u64>,
    pub countdown_total: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub phase: String,
    pub status_text: String,
    pub focus_seconds: u64,
    pub work_seconds: u64,
    pub break_remaining: u64,
    pub break_total: u64,
    pub pending_remaining: u64,
    pub queued: bool,
    pub in_meeting: bool,
    pub in_presentation: bool,
    pub external_display: bool,
    pub mirroring: bool,
    pub workstation_display: bool,
    pub external_displays: Vec<ExternalDisplayItem>,
    pub tv_display: bool,
    pub tv_name: Option<String>,
    pub tv_prompt_remaining: u64,
    pub meeting_prompt: bool,
    pub display_prompt: bool,
    pub idle_seconds: u64,
    pub sedentary_seconds: u64,
    pub delay_left: u32,
    pub hint: Option<Hint>,
    pub today_focus_seconds: i64,
    pub today_break_seconds: i64,
    pub today_break_count: i64,
    pub today_meeting_seconds: i64,
    pub today_delay_count: i64,
    pub config: Config,
    pub version: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DayStats {
    pub date: String,
    pub focus_seconds: i64,
    pub break_seconds: i64,
    pub break_count: i64,
    pub meeting_seconds: i64,
    pub delay_count: i64,
    pub sedentary_count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Stats {
    pub today: DayStats,
    pub days: Vec<DayStats>,
    pub total_focus_seconds: i64,
    pub total_break_count: i64,
    pub total_meeting_seconds: i64,
}
