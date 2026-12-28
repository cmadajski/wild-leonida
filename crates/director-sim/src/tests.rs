use super::*;
use director_core::WorldSnapshot;

fn defaults() -> Config {
    toml::from_str(DEFAULTS).unwrap()
}

#[test]
fn same_seed_replays_the_same_decisions() {
    let run = |seed| simulate(defaults(), Scenario::RuralDrive, seed, 1).unwrap();
    let first = run(42);
    assert!(!first.trace.is_empty());
    assert_eq!(first, run(42));
    assert_ne!(first.trace, run(43).trace);
}

#[test]
fn thousand_sessions_respect_caps_and_close_every_reservation() {
    let stats = simulate(defaults(), Scenario::RuralDrive, 42, 1000).unwrap();
    assert_eq!(stats.violations, 0);
    assert_eq!(stats.reservations, stats.outcomes.values().sum::<u64>());
    assert_eq!(stats.activations.len(), 3);
    assert!(stats.quiet_samples[&Suppression::NoEvent] > 0);
    assert!(stats.min_spacing_secs.unwrap() >= defaults().quiet_secs.into());
}

#[test]
fn no_sites_means_no_work() {
    let stats = simulate(defaults(), Scenario::NoSites, 42, 1).unwrap();
    assert_eq!(stats.reservations, 0);
    assert_eq!(stats.peak, Budget::default());
    assert!(stats.quiet_samples[&Suppression::NoCandidate] > 0);
}

#[test]
fn injected_failures_never_reach_activation() {
    let stats = simulate(defaults(), Scenario::StagingFailure, 42, 20).unwrap();
    assert!(stats.outcomes[&Outcome::CreationFailed] > 0);
    assert!(stats.activations.is_empty());
    assert_eq!(stats.violations, 0);
}

#[test]
fn invalid_tuning_is_rejected_before_scheduling() {
    let mut cfg = defaults();
    cfg.interval_max_secs = cfg.interval_min_secs - 1;
    assert!(Director::new(cfg, 0).is_err());
    cfg = defaults();
    cfg.budget.npcs = 7;
    assert!(Director::new(cfg, 0).is_err());
    assert!(toml::from_str::<Config>(&format!("unknown = 1\n{DEFAULTS}")).is_err());
}

// Force one two-resource roadside plan so failures can occur mid-staging.
fn setup() -> (Director, WorldSnapshot, Mock) {
    let mut config = defaults();
    config.weights.no_event = 0;
    config.interval_min_secs = 1;
    config.interval_max_secs = 1;
    let mut s = rural_drive();
    s.supported = vec![Family::RoadsideDiscovery];
    s.sites.truncate(1);
    let mut director = Director::new(config, 42).unwrap();
    let mut world = Mock::default();
    assert_eq!(
        director.tick(&s, &mut world),
        Event::Quiet(Suppression::Grace)
    );
    s.second = config.grace_secs.into();
    (director, s, world)
}

#[test]
fn no_plan_if_ineligible_unsupported_unsafe_or_over_budget() {
    use Suppression::*;
    let (mut director, mut s, mut world) = setup();
    s.high_intensity = true;
    assert_eq!(director.tick(&s, &mut world), Event::Quiet(Intensity));
    s.high_intensity = false;
    s.supported.clear();
    s.second += 2;
    assert_eq!(director.tick(&s, &mut world), Event::Quiet(NoCandidate));
    s.supported.push(Family::RoadsideDiscovery);
    s.sites[0].safe_to_stage = false;
    s.second += 2;
    assert_eq!(director.tick(&s, &mut world), Event::Quiet(NoCandidate));
    s.sites[0].safe_to_stage = true;
    for distance in [79, 251] {
        s.sites[0].distance_m = distance;
        s.second += 2;
        assert_eq!(director.tick(&s, &mut world), Event::Quiet(NoCandidate));
    }
    s.free_roam = false;
    s.second += 2;
    assert_eq!(director.tick(&s, &mut world), Event::Quiet(Ineligible));
    let mut config = defaults();
    config.budget = Budget::default();
    let stats = simulate(config, Scenario::RuralDrive, 42, 1).unwrap();
    assert_eq!(stats.reservations, 0);
}

fn partial() -> (Director, WorldSnapshot, Mock, Plan) {
    let (mut director, mut s, mut world) = setup();
    let Event::Reserved(plan) = director.tick(&s, &mut world) else {
        panic!("expected reservation")
    };
    assert_eq!(world.counts(), Budget::default());
    s.second += 1;
    assert_eq!(director.tick(&s, &mut world), Event::Staging);
    assert_eq!(world.counts().vehicles, 1);
    (director, s, world, plan)
}

#[test]
fn failed_or_expired_staging_releases_partial_resources_once() {
    for reason in [
        Outcome::CreationFailed,
        Outcome::StageTimeout,
        Outcome::Invalidated,
        Outcome::SessionReset,
    ] {
        let (mut director, mut s, mut world, plan) = partial();
        s.second += 1;
        match reason {
            Outcome::CreationFailed => world.fail_second = true,
            Outcome::StageTimeout => s.second = plan.stage_before,
            Outcome::Invalidated => s.sites[0].safe_to_stage = false,
            Outcome::SessionReset => {
                s.session += 1;
                s.second = 0;
            }
            _ => unreachable!(),
        }
        assert_eq!(director.tick(&s, &mut world), Event::Closed(reason));
        assert_eq!(director.cancel(&mut world), None);
        assert_eq!(world.counts(), Budget::default());
        assert_eq!(world.bad_releases, 0);
    }
}

#[test]
fn cancellation_is_idempotent_and_old_samples_cannot_restage() {
    let (mut director, mut s, mut world, plan) = partial();
    assert_eq!(
        director.tick(&s, &mut world),
        Event::Quiet(Suppression::Stale)
    );
    assert_eq!(
        director.cancel(&mut world),
        Some(Event::Closed(Outcome::Cancelled))
    );
    assert_eq!(director.cancel(&mut world), None);
    assert_eq!(world.bad_releases, 0);
    assert_eq!(world.counts(), Budget::default());
    s.second += 89;
    assert_eq!(
        director.tick(&s, &mut world),
        Event::Quiet(Suppression::Cooldown)
    );
    s.second += 1;
    assert!(matches!(director.tick(&s, &mut world), Event::Reserved(_)));
    s.second += 1;
    director.tick(&s, &mut world);
    s.second += 1;
    assert_eq!(director.tick(&s, &mut world), Event::Activated);
    assert_eq!(director.resolve(plan, &mut world), None);
    assert_eq!(world.counts(), plan.family.cost());
}

#[test]
fn active_encounters_have_a_deadline_and_departure_requires_continuous_absence() {
    let (mut director, mut s, mut world, _) = partial();
    s.second += 1;
    assert_eq!(director.tick(&s, &mut world), Event::Activated);
    for distance in [350, 350, 50, 350, 350] {
        s.sites[0].distance_m = distance;
        s.second += 20;
        assert_eq!(director.tick(&s, &mut world), Event::Active);
    }
    s.second += 10;
    assert_eq!(
        director.tick(&s, &mut world),
        Event::Closed(Outcome::Departed)
    );
    assert_eq!(world.counts(), Budget::default());

    let (mut director, mut s, mut world, _) = partial();
    s.second += 1;
    assert_eq!(director.tick(&s, &mut world), Event::Activated);
    s.second += u64::from(defaults().lifetime_secs);
    assert_eq!(
        director.tick(&s, &mut world),
        Event::Closed(Outcome::Expired)
    );
    assert_eq!(world.counts(), Budget::default());
}
