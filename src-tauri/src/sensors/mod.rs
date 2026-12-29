mod apps;
mod audio;
mod camera;
mod display;
mod idle;
mod session;

use std::time::{Duration, Instant};

use crate::models::Config;

pub use display::{matches_workstation_code, ExternalDisplayInfo};

#[derive(Debug, Clone, Default)]
pub struct SensorReading {
    pub idle_seconds: f64,
    pub frontmost_bundle: Option<String>,
    pub meeting_app_running: bool,
    pub mic_active: bool,
    pub camera_active: bool,
    pub audio_output_active: bool,
    pub display_count: u32,
    pub external_display: bool,
    pub mirroring: bool,
    pub external_displays: Vec<ExternalDisplayInfo>,
    pub screen_locked: bool,
    pub meeting_app_seconds: f64,
}

const SLOW_POLL_INTERVAL: Duration = Duration::from_secs(4);

pub struct SensorHub {
    last_slow: Option<Instant>,
    frontmost_since: Option<Instant>,
    reading: SensorReading,
}

impl SensorHub {
    pub fn new() -> Self {
        Self {
            last_slow: None,
            frontmost_since: None,
            reading: SensorReading::default(),
        }
    }

    pub fn sample(&mut self, cfg: &Config, now: Instant, check_media: bool) -> SensorReading {
        self.reading.screen_locked = session::screen_locked();
        let display_info = display::info();
        self.reading.display_count = display_info.count;
        self.reading.external_display = display_info.external_display;
        self.reading.mirroring = display_info.mirroring;
        self.reading.external_displays = display_info.external_displays;

        if self.reading.screen_locked || !check_media {
            self.reading.idle_seconds = if self.reading.screen_locked {
                idle::idle_seconds()
            } else {
                0.0
            };
            self.reading.mic_active = false;
            self.reading.camera_active = false;
            self.reading.audio_output_active = false;
            self.reading.meeting_app_running = false;
            self.frontmost_since = None;
            self.reading.meeting_app_seconds = 0.0;
            return self.reading.clone();
        }

        self.reading.idle_seconds = idle::idle_seconds();

        let slow = self
            .last_slow
            .map(|t| now.duration_since(t) >= SLOW_POLL_INTERVAL)
            .unwrap_or(true);
        if slow {
            self.last_slow = Some(now);
            let (mic, output) = audio::status();
            self.reading.mic_active = mic;
            self.reading.audio_output_active = output;
            self.reading.camera_active = if cfg.detect_camera {
                camera::camera_in_use()
            } else {
                false
            };
            self.reading.frontmost_bundle = apps::frontmost_bundle_id();
            let front_is_meeting = self
                .reading
                .frontmost_bundle
                .as_deref()
                .map(|b| is_meeting_app(cfg, b))
                .unwrap_or(false);
            // Only enumerate all running apps when media is active and frontmost isn't already a known meeting app.
            self.reading.meeting_app_running = if front_is_meeting {
                true
            } else if self.reading.mic_active || self.reading.camera_active {
                apps::any_running_matches(|bundle| is_meeting_app(cfg, bundle))
            } else {
                false
            };
        }

        let front_is_meeting = self
            .reading
            .frontmost_bundle
            .as_ref()
            .map(|b| is_meeting_app(cfg, b))
            .unwrap_or(false);
        if front_is_meeting {
            if self.frontmost_since.is_none() {
                self.frontmost_since = Some(now);
            }
        } else {
            self.frontmost_since = None;
        }
        self.reading.meeting_app_seconds = self
            .frontmost_since
            .map(|t| now.duration_since(t).as_secs_f64())
            .unwrap_or(0.0);

        self.reading.clone()
    }
}

pub fn is_meeting_app(cfg: &Config, bundle: &str) -> bool {
    cfg.meeting_apps
        .iter()
        .any(|m| m.eq_ignore_ascii_case(bundle))
}

#[cfg(test)]
mod tests {
    #[test]
    fn sensors_smoke() {
        println!("idle = {}", super::idle::idle_seconds());
        println!("frontmost = {:?}", super::apps::frontmost_bundle_id());
        println!("running = {:?}", super::apps::running_bundle_ids().len());
        println!("mic = {}", super::audio::mic_in_use());
        println!("output = {}", super::audio::output_active());
        println!("camera = {}", super::camera::camera_in_use());
        println!("display = {:?}", super::display::info());
        println!("locked = {}", super::session::screen_locked());
    }
}
