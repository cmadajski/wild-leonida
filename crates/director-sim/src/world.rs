use std::collections::BTreeMap;

use director_core::{
    Budget, Config, Event, Family, Kind, Plan, SimWorld, Site, Suppression, WorldSnapshot,
};

/// Fake handles only. Keep the plan alongside each resource so the simulator
/// can detect a leak or a second simultaneous owner independently of the core.
#[derive(Default)]
pub struct Mock {
    next: u64,
    entities: BTreeMap<(u64, u64), (Plan, Kind)>,
    pub fail_second: bool,
    pub bad_releases: u32,
}

impl SimWorld for Mock {
    fn create(&mut self, plan: Plan, kind: Kind) -> Option<u64> {
        if self.fail_second && self.entities.len() == 1 {
            return None;
        }
        self.next += 1;
        self.entities
            .insert((plan.session, self.next), (plan, kind));
        Some(self.next)
    }

    fn release(&mut self, session: u64, handle: u64) {
        if self.entities.remove(&(session, handle)).is_none() {
            self.bad_releases += 1;
        }
    }
}

impl Mock {
    pub fn counts(&self) -> Budget {
        let mut budget = Budget::default();
        for (_, kind) in self.entities.values() {
            match kind {
                Kind::Npc => budget.npcs += 1,
                Kind::Vehicle => budget.vehicles += 1,
                Kind::Object => budget.objects += 1,
            }
        }
        budget
    }

    /// Check observed resources and transitions, not the director's internal ledger.
    pub fn valid_step(
        &self,
        config: &Config,
        s: &WorldSnapshot,
        event: Event,
        before: Option<Plan>,
        after: Option<Plan>,
        counts: Budget,
    ) -> bool {
        if !counts.fits(config.budget) || self.entities.values().any(|(p, _)| Some(*p) != after) {
            return false;
        }
        let allowed = |p: Plan| {
            s.player_ready
                && s.free_roam
                && !s.high_intensity
                && p.session == s.session
                && s.second < p.stage_before
                && s.supported.contains(&p.family)
                && p.family.cost().fits(config.budget)
                && s.sites.iter().any(|site| {
                    site.id == p.site_id
                        && site.safe_to_stage
                        && (config.min_distance_m..=config.max_distance_m)
                            .contains(&site.distance_m)
                })
        };
        match event {
            Event::Quiet(Suppression::Stale) => before == after,
            Event::Quiet(_) => before.is_none() && after.is_none(),
            Event::Reserved(p) => {
                before.is_none() && after == Some(p) && self.entities.is_empty() && allowed(p)
            }
            Event::Staging | Event::Activated => {
                before == after
                    && after.is_some_and(|p| {
                        let required = p.family.cost();
                        allowed(p)
                            && counts.fits(required)
                            && !self.entities.is_empty()
                            && (counts == required) == (event == Event::Activated)
                    })
            }
            Event::Active => before == after && after.is_some_and(|p| counts == p.family.cost()),
            Event::Closed(_) => before.is_some() && after.is_none() && self.entities.is_empty(),
        }
    }
}

pub fn rural_drive() -> WorldSnapshot {
    WorldSnapshot {
        session: 1,
        second: 0,
        player_ready: true,
        free_roam: true,
        high_intensity: false,
        supported: vec![
            Family::RoadsideDiscovery,
            Family::HostilePatrol,
            Family::RivalGroups,
        ],
        sites: vec![
            Site {
                id: 1,
                distance_m: 120,
                safe_to_stage: true,
            },
            Site {
                id: 2,
                distance_m: 170,
                safe_to_stage: true,
            },
        ],
    }
}
