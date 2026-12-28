//! Deterministic, single-slot encounter prototype. No SDK, system clock or I/O.

mod catalog;

pub use catalog::{Budget, Config, Family, Kind, Weights};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Site {
    pub id: u32,
    pub distance_m: u32,
    pub safe_to_stage: bool,
}

/// Positive evidence is required: unknown free-roam status must be false.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorldSnapshot {
    pub session: u64,
    pub second: u64,
    pub player_ready: bool,
    pub free_roam: bool,
    pub high_intensity: bool,
    pub supported: Vec<Family>,
    pub sites: Vec<Site>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub session: u64,
    pub id: u64,
    pub family: Family,
    pub site_id: u32,
    pub stage_before: u64,
}

/// Model of a synchronous *simulated* world. IDs are scoped to their session.
/// A live adapter will need asynchronous streaming and acknowledged cleanup.
pub trait SimWorld {
    fn create(&mut self, plan: Plan, kind: Kind) -> Option<u64>;
    fn release(&mut self, session: u64, handle: u64);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Resolved,
    Departed,
    Expired,
    Cancelled,
    SessionReset,
    Invalidated,
    StageTimeout,
    CreationFailed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Suppression {
    Stale,
    Ineligible,
    Intensity,
    Grace,
    Cooldown,
    NoCandidate,
    NoEvent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Quiet(Suppression),
    Reserved(Plan),
    Staging,
    Activated,
    Active,
    Closed(Outcome),
}

enum Phase {
    Staging,
    Active {
        since: u64,
        outside_since: Option<u64>,
    },
}

struct Instance {
    plan: Plan,
    phase: Phase,
    owned: Vec<u64>,
}

pub struct Director {
    config: Config,
    rng: fastrand::Rng,
    last_sample: Option<(u64, u64)>,
    eligible_since: Option<u64>,
    next_tick: u64,
    next_due: u64,
    next_id: u64,
    previous: Option<Plan>,
    current: Option<Instance>,
}

impl Director {
    pub fn new(config: Config, seed: u64) -> Result<Self, &'static str> {
        config.validate()?;
        Ok(Self {
            config,
            rng: fastrand::Rng::with_seed(seed),
            last_sample: None,
            eligible_since: None,
            next_tick: 0,
            next_due: 0,
            next_id: 1,
            previous: None,
            current: None,
        })
    }

    pub fn current(&self) -> Option<Plan> {
        self.current.as_ref().map(|i| i.plan)
    }

    /// Accept at most one observation per simulated second. A newer generation
    /// may restart its clock; an older observation must never advance staging.
    pub fn tick(&mut self, s: &WorldSnapshot, world: &mut impl SimWorld) -> Event {
        use Suppression::*;
        let stamp = (s.session, s.second);
        if self.last_sample.is_some_and(|last| stamp <= last) {
            return Event::Quiet(Stale);
        }
        let last = self.last_sample.replace(stamp);
        let eligible = s.player_ready && s.free_roam;
        if last.is_some_and(|(session, _)| session != s.session) {
            self.previous = None;
            self.next_tick = 0;
            self.next_due = 0;
            self.eligible_since = eligible.then_some(s.second);
            if self.current.is_some() {
                return self.close(Outcome::SessionReset, world);
            }
        }
        if !eligible {
            self.eligible_since = None;
            return if self.current.is_some() {
                self.close(Outcome::Invalidated, world)
            } else {
                Event::Quiet(Ineligible)
            };
        }
        let since = *self.eligible_since.get_or_insert(s.second);
        if self.current.is_some() {
            return self.advance(s, world);
        }
        if s.high_intensity {
            return Event::Quiet(Intensity);
        }
        if s.second - since < u64::from(self.config.grace_secs) {
            return Event::Quiet(Grace);
        }
        if s.second < self.next_tick.max(self.next_due) {
            return Event::Quiet(Cooldown);
        }
        self.next_tick = s.second.saturating_add(self.config.tick_secs.into());
        self.choose(s)
    }

    fn choose(&mut self, s: &WorldSnapshot) -> Event {
        // Bounded integer weights. A repeat halves the weight of a family
        // and, independently, of a site. Keep a quiet choice per safe site.
        let cfg = self.config;
        let mut candidates = Vec::new();
        let mut total = 0;
        for site in s.sites.iter().take(16).filter(|site| site.valid(cfg)) {
            total += u32::from(cfg.weights.no_event) * 4;
            for family in Family::ALL {
                let mut weight = cfg.weights.for_family(family) * 4;
                if weight == 0 || !s.supported.contains(&family) || !family.cost().fits(cfg.budget)
                {
                    continue;
                }
                if let Some(previous) = self.previous {
                    if previous.family == family {
                        weight /= 2;
                    }
                    if previous.site_id == site.id {
                        weight /= 2;
                    }
                }
                total += weight;
                candidates.push((family, site.id, weight));
            }
        }
        if candidates.is_empty() {
            return Event::Quiet(Suppression::NoCandidate);
        }
        let delay = self.rng.u32(cfg.interval_min_secs..=cfg.interval_max_secs);
        self.next_due = s.second.saturating_add(delay.into());
        let mut roll = self.rng.u32(0..total);
        for (family, site_id, weight) in candidates {
            if roll < weight {
                let plan = Plan {
                    session: s.session,
                    id: self.next_id,
                    family,
                    site_id,
                    stage_before: s.second.saturating_add(cfg.staging_secs.into()),
                };
                self.next_id += 1;
                self.current = Some(Instance {
                    plan,
                    phase: Phase::Staging,
                    owned: Vec::new(),
                });
                return Event::Reserved(plan);
            }
            roll -= weight;
        }
        Event::Quiet(Suppression::NoEvent)
    }

    fn advance(&mut self, s: &WorldSnapshot, world: &mut impl SimWorld) -> Event {
        let instance = self.current.as_mut().expect("occupied slot");
        let plan = instance.plan;
        let site = s.sites.iter().find(|site| site.id == plan.site_id);
        match &mut instance.phase {
            Phase::Staging => {
                if s.second >= plan.stage_before {
                    return self.close(Outcome::StageTimeout, world);
                }
                if s.high_intensity
                    || !s.supported.contains(&plan.family)
                    || !site.is_some_and(|site| site.valid(self.config))
                {
                    return self.close(Outcome::Invalidated, world);
                }
                let resources = plan.family.resources();
                let kind = resources[instance.owned.len()];
                let Some(handle) = world.create(plan, kind) else {
                    return self.close(Outcome::CreationFailed, world);
                };
                instance.owned.push(handle);
                if instance.owned.len() < resources.len() {
                    return Event::Staging;
                }
                instance.phase = Phase::Active {
                    since: s.second,
                    outside_since: None,
                };
                self.previous = Some(plan);
                Event::Activated
            }
            Phase::Active {
                since,
                outside_since,
            } => {
                if s.second - *since >= u64::from(self.config.lifetime_secs) {
                    return self.close(Outcome::Expired, world);
                }
                if site.is_some_and(|site| site.distance_m <= self.config.max_distance_m) {
                    *outside_since = None;
                } else if s.second - *outside_since.get_or_insert(s.second)
                    >= u64::from(self.config.departure_secs)
                {
                    return self.close(Outcome::Departed, world);
                }
                Event::Active
            }
        }
    }

    /// A late resolution must not close a different encounter.
    pub fn resolve(&mut self, plan: Plan, world: &mut impl SimWorld) -> Option<Event> {
        let instance = self.current.as_ref()?;
        (instance.plan == plan && matches!(instance.phase, Phase::Active { .. }))
            .then(|| self.close(Outcome::Resolved, world))
    }

    pub fn cancel(&mut self, world: &mut impl SimWorld) -> Option<Event> {
        self.current.as_ref()?;
        Some(self.close(Outcome::Cancelled, world))
    }

    fn close(&mut self, outcome: Outcome, world: &mut impl SimWorld) -> Event {
        let instance = self.current.take().expect("occupied slot");
        for handle in instance.owned {
            world.release(instance.plan.session, handle);
        }
        if outcome != Outcome::SessionReset {
            let (_, now) = self.last_sample.expect("reserved from a sample");
            self.next_due = self
                .next_due
                .max(now.saturating_add(self.config.quiet_secs.into()));
        }
        Event::Closed(outcome)
    }
}

impl Site {
    fn valid(&self, cfg: Config) -> bool {
        self.safe_to_stage && (cfg.min_distance_m..=cfg.max_distance_m).contains(&self.distance_m)
    }
}
