export interface Config {
  work_minutes: number;
  break_minutes: number;
  delay_minutes: number;
  delay_quota: number;
  unlock_release_count: number;
  idle_pause_seconds: number;
  idle_reset_seconds: number;
  sedentary_minutes: number;
  meeting_apps: string[];
  workstation_display_codes: string[];
  detect_camera: boolean;
  launch_at_login: boolean;
  show_menu_bar_time: boolean;
  notifications_enabled: boolean;
}

export interface ExternalDisplayItem {
  name: string;
  code: string;
  is_tv: boolean;
  is_workstation: boolean;
}

export interface Hint {
  kind: string;
  title: string;
  body: string;
  countdown_seconds: number | null;
  countdown_total: number | null;
}

export interface Snapshot {
  phase: string;
  status_text: string;
  focus_seconds: number;
  work_seconds: number;
  break_remaining: number;
  break_total: number;
  pending_remaining: number;
  queued: boolean;
  in_meeting: boolean;
  in_presentation: boolean;
  external_display: boolean;
  mirroring: boolean;
  workstation_display: boolean;
  external_displays: ExternalDisplayItem[];
  tv_display: boolean;
  tv_name: string | null;
  tv_prompt_remaining: number;
  meeting_prompt: boolean;
  display_prompt: boolean;
  idle_seconds: number;
  sedentary_seconds: number;
  delay_left: number;
  hint: Hint | null;
  today_focus_seconds: number;
  today_break_seconds: number;
  today_break_count: number;
  today_meeting_seconds: number;
  today_delay_count: number;
  config: Config;
  version: string;
}

export interface DayStats {
  date: string;
  focus_seconds: number;
  break_seconds: number;
  break_count: number;
  meeting_seconds: number;
  delay_count: number;
  sedentary_count: number;
}

export interface Stats {
  today: DayStats;
  days: DayStats[];
  total_focus_seconds: number;
  total_break_count: number;
  total_meeting_seconds: number;
}

export const defaultConfig: Config = {
  work_minutes: 40,
  break_minutes: 3,
  delay_minutes: 5,
  delay_quota: 1,
  unlock_release_count: 3,
  idle_pause_seconds: 60,
  idle_reset_seconds: 300,
  sedentary_minutes: 60,
  meeting_apps: [
    "us.zoom.xos",
    "com.microsoft.teams2",
    "com.microsoft.teams",
    "com.tencent.meeting",
    "com.tencent.meeting.mac",
    "com.bytedance.feishu",
    "com.alibaba.DingTalkMac",
    "com.tencent.xinWeChat",
  ],
  workstation_display_codes: [],
  detect_camera: true,
  launch_at_login: false,
  show_menu_bar_time: true,
  notifications_enabled: true,
};

export function fmt(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  const m = Math.floor(s / 60);
  const r = s % 60;
  return `${String(m).padStart(2, "0")}:${String(r).padStart(2, "0")}`;
}

export function fmtMinutes(seconds: number): string {
  const m = Math.round(seconds / 60);
  if (m < 60) return `${m} 分钟`;
  const h = Math.floor(m / 60);
  return `${h} 小时 ${m % 60} 分`;
}
