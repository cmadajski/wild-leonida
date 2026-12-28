//! A manual measurement for later review, never a validated spawn site.

use pengvin_kit::prelude::{Host, Kit, LogLevel, Vec3};

struct Reading {
    position: Vec3,
    heading_rad: f32,
    ground_z: f32,
}

fn measure(host: Host, player_ready: bool) -> Result<Reading, &'static str> {
    if !player_ready || !host.natives().on_script_thread() {
        return Err("player or script thread not ready");
    }
    let game = host.game();
    if game.is_switching_character() || game.is_faded_out() {
        return Err("scene transition");
    }
    let player = game.player().ok_or("player unavailable")?;
    if !player.exists() || player.is_dead() || !player.is_on_foot() || player.is_swimming() {
        return Err("stand on land, on foot");
    }
    // The kit returns None for unavailable or non-finite measurements.
    let position = player.position().ok_or("position unavailable")?;
    let heading_rad = player.heading().ok_or("heading unavailable")?;
    let ground_z = game.ground_below(position).ok_or("ground unavailable")?;
    Ok(Reading {
        position,
        heading_rad,
        ground_z,
    })
}

pub(super) fn record(host: Host, frame: u32, player_ready: bool) {
    match measure(host, player_ready) {
        Ok(reading) => {
            let Vec3 { x, y, z } = reading.position;
            host.log(LogLevel::Info, &format!(
                "survey candidate frame={frame} x={x:.3} y={y:.3} z={z:.3} ground_z={:.3} heading_rad={:.4}",
                reading.ground_z, reading.heading_rad,
            ));
            host.toast("Wild Leonida: site logged", 2000);
        }
        Err(reason) => {
            host.log(
                LogLevel::Info,
                &format!("survey skipped frame={frame}: {reason}"),
            );
            host.toast(&format!("Survey skipped: {reason}"), 2000);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Probe;
    use pengvin_kit::prelude::{MOD_SHIFT, VK_F8};
    use pengvin_test::{Title, World};

    #[test]
    fn only_the_bound_chord_records_a_measurement_and_never_changes_the_world() {
        let title = Title::start::<Probe>();
        {
            let mut world = title.world();
            world.player.position = [1.25, -2.5, 3.0];
            world.player.heading = 0.5;
            world.ground = Some(2.0);
        }
        let before = title.world().clone();
        title.press(VK_F8);
        assert!(title.calls("PLAYER::PLAYER_PED_ID").is_empty());
        title.press_with(VK_F8, MOD_SHIFT);
        title.wait(3000);
        assert!(
            title
                .log()
                .iter()
                .any(|line| line.contains("survey candidate")
                    && line.contains("x=1.250 y=-2.500 z=3.000 ground_z=2.000 heading_rad=0.5000"))
        );
        assert_eq!(title.calls("ENTITY::GET_ENTITY_COORDS").len(), 1);
        assert_eq!(title.take_toasts().len(), 1);
        assert!(title.take_sent().is_empty());
        assert_eq!(*title.world(), before);
    }

    #[test]
    fn requests_during_loading_are_dropped_not_replayed() {
        let title = Title::start::<Probe>();
        title.world().loaded = false;
        title.press_with(VK_F8, MOD_SHIFT);
        title.world().loaded = true;
        title.wait(3000);
        assert!(
            title
                .log()
                .iter()
                .any(|line| line.contains("survey skipped"))
        );
        assert!(title.calls("PLAYER::PLAYER_PED_ID").is_empty());
    }

    #[test]
    fn refuses_transitions_death_water_vehicles_and_incomplete_readings() {
        let title = Title::start::<Probe>();
        let skipped = |setup: fn(&mut World), reason: &str| {
            let mut world = World::default();
            setup(&mut world);
            *title.world() = world;
            title.press_with(VK_F8, MOD_SHIFT);
            assert_eq!(title.take_toasts(), [format!("Survey skipped: {reason}")]);
        };
        skipped(|w| w.faded_out = true, "scene transition");
        skipped(|w| w.switching_character = true, "scene transition");
        skipped(|w| w.player.health = 0, "stand on land, on foot");
        skipped(|w| w.player.swimming = true, "stand on land, on foot");
        skipped(
            |w| w.vehicle = Some(Default::default()),
            "stand on land, on foot",
        );
        skipped(|w| w.player.position[0] = f32::NAN, "position unavailable");
        skipped(|w| w.player.heading = f32::INFINITY, "heading unavailable");
        skipped(|w| w.ground = None, "ground unavailable");
        assert!(
            title
                .log()
                .iter()
                .all(|line| !line.contains("survey candidate"))
        );
    }
}
