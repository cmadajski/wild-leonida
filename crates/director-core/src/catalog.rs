use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    RoadsideDiscovery,
    HostilePatrol,
    RivalGroups,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    pub npcs: u8,
    pub vehicles: u8,
    pub objects: u8,
}

impl Budget {
    pub fn fits(self, cap: Self) -> bool {
        self.npcs <= cap.npcs && self.vehicles <= cap.vehicles && self.objects <= cap.objects
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Npc,
    Vehicle,
    Object,
}

// Only simulated resource requirements, not instructions for live spawning.
impl Family {
    pub(crate) const ALL: [Self; 3] = [
        Self::RoadsideDiscovery,
        Self::HostilePatrol,
        Self::RivalGroups,
    ];

    pub fn resources(self) -> &'static [Kind] {
        use Kind::*;
        match self {
            Self::RoadsideDiscovery => &[Vehicle, Object],
            Self::HostilePatrol => &[Npc; 3],
            Self::RivalGroups => &[Npc; 6],
        }
    }

    pub fn cost(self) -> Budget {
        let mut cost = Budget::default();
        for kind in self.resources() {
            match kind {
                Kind::Npc => cost.npcs += 1,
                Kind::Vehicle => cost.vehicles += 1,
                Kind::Object => cost.objects += 1,
            }
        }
        cost
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Weights {
    pub roadside_discovery: u16,
    pub hostile_patrol: u16,
    pub rival_groups: u16,
    pub no_event: u16,
}

impl Weights {
    pub(crate) fn for_family(self, family: Family) -> u32 {
        u32::from(match family {
            Family::RoadsideDiscovery => self.roadside_discovery,
            Family::HostilePatrol => self.hostile_patrol,
            Family::RivalGroups => self.rival_groups,
        })
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub tick_secs: u32,
    pub grace_secs: u32,
    pub quiet_secs: u32,
    pub interval_min_secs: u32,
    pub interval_max_secs: u32,
    pub staging_secs: u32,
    pub lifetime_secs: u32,
    pub departure_secs: u32,
    pub min_distance_m: u32,
    pub max_distance_m: u32,
    pub weights: Weights,
    pub budget: Budget,
}

impl Config {
    pub fn validate(self) -> Result<(), &'static str> {
        if self.tick_secs == 0
            || self.staging_secs == 0
            || self.lifetime_secs == 0
            || self.departure_secs == 0
        {
            return Err("tick, staging, lifetime and departure must be positive");
        }
        if self.interval_min_secs == 0 || self.interval_min_secs > self.interval_max_secs {
            return Err("invalid scheduling interval range");
        }
        if self.min_distance_m == 0 || self.min_distance_m > self.max_distance_m {
            return Err("invalid site distance range");
        }
        if !self.budget.fits(Budget {
            npcs: 6,
            vehicles: 2,
            objects: 4,
        }) {
            return Err("budget exceeds the prototype limit (6 NPCs, 2 vehicles, 4 objects)");
        }
        Ok(())
    }
}
