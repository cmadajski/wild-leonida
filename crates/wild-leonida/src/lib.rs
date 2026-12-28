//! Observation only. The host's ready flag does not establish free roam.

mod survey;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use pengvin_kit::prelude::{Host, Kit, LogLevel, NativeMod, VK_F8, declare_mod};

struct Probe {
    host: Host,
    sample: Mutex<Sample>,
    survey_requested: Arc<AtomicBool>,
}

#[derive(Default)]
struct Sample {
    last_ready: Option<bool>,
    elapsed: f64,
}

impl NativeMod for Probe {
    fn init(host: Host) -> Result<Self, String> {
        // The host dispatches actions before tick. Use this frame's readiness
        // and coalesce repeated presses instead of queueing work across loads.
        let survey_requested = Arc::new(AtomicBool::new(false));
        let request = Arc::clone(&survey_requested);
        if let Err(reason) = host
            .hotkey("survey", "Survey roadside site")
            .description("Log your position, heading and ground height while on foot.")
            .key(VK_F8)
            .shift()
            .on_press(move || request.store(true, Ordering::Relaxed))
        {
            host.log(LogLevel::Warn, &format!("survey unavailable: {reason}"));
        }
        host.log(
            LogLevel::Info,
            &format!(
                "initialized: observation only; title timestamp={} image_size={}",
                host.title_timestamp(),
                host.title_image_size(),
            ),
        );
        Ok(Self {
            host,
            sample: Mutex::default(),
            survey_requested,
        })
    }

    fn tick(&self, frame: u32, dt: f64, player_ready: bool) {
        if self.survey_requested.swap(false, Ordering::Relaxed) {
            survey::record(self.host, frame, player_ready);
        }

        // Never wait on the script thread. Coalesce rapid changes during loads.
        let Ok(mut sample) = self.sample.try_lock() else {
            return;
        };
        sample.elapsed += dt;
        if sample.last_ready.is_some()
            && (sample.elapsed < 2.0 || sample.last_ready == Some(player_ready))
        {
            return;
        }
        sample.last_ready = Some(player_ready);
        sample.elapsed = 0.0;
        drop(sample);

        let script_thread = self.host.natives().on_script_thread();
        self.host.log(
            LogLevel::Info,
            &format!(
                "tick frame={frame} player_ready={player_ready} script_thread={script_thread}"
            ),
        );
    }

    fn shutdown(&self) {
        self.host.log(LogLevel::Info, "shutdown");
    }
}

declare_mod!(Probe);

#[cfg(test)]
mod tests {
    use super::*;
    use pengvin_test::Title;

    #[test]
    fn observes_loading_and_readiness_without_spamming_or_acting() {
        let title = Title::start::<Probe>();
        title.world().loaded = false;
        title.frame();
        title.world().loaded = true;
        title.wait(1_000);
        assert_eq!(title.log().len(), 2);
        title.wait(10_000);
        let lines = title.log();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].contains("observation only"));
        assert!(lines[1].contains("player_ready=false script_thread=true"));
        assert!(lines[2].contains("player_ready=true script_thread=true"));
        assert!(title.calls("PLAYER::PLAYER_PED_ID").is_empty());
        assert!(title.calls("ENTITY::GET_ENTITY_COORDS").is_empty());
        assert!(title.take_toasts().is_empty());
        assert!(title.take_sent().is_empty());
        assert!(title.errors().is_empty());
        drop(title); // The SDK calls shutdown and checks for callback panics.
    }
}
