mod world;

use std::{collections::BTreeMap, error::Error, fs, num::NonZeroU32, path::PathBuf};

use clap::{Parser, ValueEnum};
use director_core::{Budget, Config, Director, Event, Family, Outcome, Plan, Suppression};
use serde::Serialize;
use world::{Mock, rural_drive};

const DEFAULTS: &str = include_str!("../../../config/defaults.toml");
const SESSION_SECONDS: u64 = 1800;

#[derive(Clone, Copy, Debug, ValueEnum, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Scenario {
    RuralDrive,
    NoSites,
    StagingFailure,
}

#[derive(Parser)]
#[command(about = "Simulate 30-minute encounter sessions without PengVIn")]
struct Args {
    #[arg(long, value_enum, default_value = "rural-drive")]
    scenario: Scenario,
    #[arg(long, default_value_t = 42)]
    seed: u64,
    /// Number of consecutive seeds to simulate.
    #[arg(long, default_value = "1")]
    batch: NonZeroU32,
    /// Use a custom TOML file instead of the built-in config/defaults.toml.
    #[arg(long)]
    config: Option<PathBuf>,
    /// Write the JSON report to this file instead of stdout.
    #[arg(long)]
    output: Option<PathBuf>,
}

#[derive(Default, Debug, PartialEq, Serialize)]
struct Stats {
    reservations: u64,
    activations: BTreeMap<Family, u64>,
    outcomes: BTreeMap<Outcome, u64>,
    quiet_samples: BTreeMap<Suppression, u64>,
    min_spacing_secs: Option<u64>,
    max_spacing_secs: Option<u64>,
    peak: Budget,
    violations: u64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    trace: Vec<(u64, Event)>,
}

impl Stats {
    fn record(
        &mut self,
        second: u64,
        event: Event,
        plan: Option<Plan>,
        counts: Budget,
        last_start: &mut Option<u64>,
    ) {
        self.peak.npcs = self.peak.npcs.max(counts.npcs);
        self.peak.vehicles = self.peak.vehicles.max(counts.vehicles);
        self.peak.objects = self.peak.objects.max(counts.objects);
        match event {
            Event::Quiet(reason) => *self.quiet_samples.entry(reason).or_default() += 1,
            Event::Reserved(_) => self.reservations += 1,
            Event::Activated => {
                if let Some(p) = plan {
                    *self.activations.entry(p.family).or_default() += 1;
                }
                if let Some(last) = last_start.replace(second) {
                    let gap = second - last;
                    self.min_spacing_secs = Some(self.min_spacing_secs.unwrap_or(gap).min(gap));
                    self.max_spacing_secs = Some(self.max_spacing_secs.unwrap_or(gap).max(gap));
                }
            }
            Event::Closed(reason) => *self.outcomes.entry(reason).or_default() += 1,
            Event::Staging | Event::Active => (),
        }
    }
}

fn simulate(
    config: Config,
    scenario: Scenario,
    seed: u64,
    batch: u32,
) -> Result<Stats, &'static str> {
    let mut stats = Stats::default();
    for index in 0..batch {
        let mut director = Director::new(config, seed.wrapping_add(index.into()))?;
        let mut world = Mock::default();
        let mut s = rural_drive();
        match scenario {
            Scenario::RuralDrive => (),
            Scenario::NoSites => s.sites.clear(),
            Scenario::StagingFailure => world.fail_second = true,
        }
        let mut last_start = None;
        for second in 0..=SESSION_SECONDS {
            s.second = second;
            s.player_ready = second >= 5;
            s.free_roam = !(800..860).contains(&second);
            s.high_intensity = (400..440).contains(&second);
            // Periodically drive away from both synthetic sites.
            for site in &mut s.sites {
                site.distance_m = if second % 180 < 125 {
                    100 + site.id * 30
                } else {
                    350
                };
            }
            let before = director.current();
            let mut event = if second == SESSION_SECONDS {
                let Some(end) = director.cancel(&mut world) else {
                    break;
                };
                end
            } else {
                director.tick(&s, &mut world)
            };
            // Investigate every other encounter, drive past the rest.
            if event == Event::Active
                && second % 30 == 0
                && let Some(plan) = before.filter(|p| p.id.is_multiple_of(2))
                && let Some(result) = director.resolve(plan, &mut world)
            {
                event = result;
            }
            let after = director.current();
            let counts = world.counts();
            if !world.valid_step(&config, &s, event, before, after, counts) {
                stats.violations += 1;
            }
            stats.record(second, event, after, counts, &mut last_start);
            if batch == 1
                && matches!(
                    event,
                    Event::Reserved(_)
                        | Event::Activated
                        | Event::Closed(_)
                        | Event::Quiet(Suppression::NoEvent)
                )
            {
                stats.trace.push((second, event));
            }
        }
        stats.violations +=
            u64::from(world.bad_releases) + u64::from(world.counts() != Budget::default());
    }
    Ok(stats)
}

fn main() -> Result<(), Box<dyn Error>> {
    let args = Args::parse();
    let custom = args.config.map(fs::read_to_string).transpose()?;
    let config = toml::from_str(custom.as_deref().unwrap_or(DEFAULTS))?;
    let stats = simulate(config, args.scenario, args.seed, args.batch.get())?;
    let report = serde_json::json!({
        "schema_version": 1, "scenario": args.scenario, "seed": args.seed, "config": config,
        "sessions": args.batch, "session_seconds": SESSION_SECONDS, "stats": stats,
    });
    let text = serde_json::to_string_pretty(&report)?;
    if let Some(path) = args.output {
        fs::write(path, text)?;
    } else {
        println!("{text}");
    }
    if stats.violations != 0 {
        return Err("simulation invariant violated".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
