//! Firing: a shell flies in three axes under gravity for seconds, splashes
//! where it meets the sea and holes a hull it meets first. The roll changes
//! the range.

mod common;

use common::*;
use engine::prelude::*;
use naval::angle;
use naval::{Event, Tuning, World};

/// The port waist gun manned, nothing moving or rolling, the enemy where the
/// start put her, with no gun crews so she does not answer, or, with `clear`,
/// far off out of the way.
fn still(clear: bool) -> World {
    let mut world = world_with("port_gun", |t: &mut Tuning| {
        t.ship.roll_deg = 0.0;
        t.enemy.crews = 0;
    });
    for ship in &mut world.ships {
        ship.sail = 0;
        ship.speed = 0.0;
    }
    world.tuning.enemy.sail = 0;
    if clear {
        world.ships[1].pos = vec2(0.0, 90_000.0);
    }
    world
}

/// Fires gun 1 at `deg` degrees and runs until the shell is down: the events,
/// and the steps from firing to the shell's end.
fn shoot(mut world: World, deg: f32) -> (Vec<Event>, u64) {
    world.ships[0].guns[1].elevation = angle::rad(deg);
    let fired = world.tick + 1;
    let mut events = press(&mut world, A);
    for _ in 0..1500 {
        events.extend(step(&mut world, Input::NONE));
        if world.shells.is_empty() {
            break;
        }
    }
    (events, world.tick - fired)
}

fn splash_range(events: &[Event]) -> Option<f32> {
    events.iter().find_map(|e| match e {
        Event::Splash { range, .. } => Some(*range),
        _ => None,
    })
}

/// The range over flat sea from `h` metres up: v cos θ / g (v sin θ + √(v² sin² θ + 2gh)).
fn range(v: f32, g: f32, h: f32, deg: f32) -> f32 {
    let th = angle::rad(deg);
    let (s, c) = (trig::sin(th), trig::cos(th));
    v * c / g * (v * s + (v * v * s * s + 2.0 * g * h).sqrt())
}

#[test]
fn a_shell_falls_where_the_textbook_says_after_seconds_in_the_air() {
    let world = still(true);
    let g = world.tuning.gunnery.clone();
    for deg in [1.0_f32, 3.0, 6.0, 10.0] {
        let (events, steps) = shoot(world.clone(), deg);
        assert!(events.iter().any(|e| matches!(e, Event::Fired { .. })));
        let got = splash_range(&events).expect("a splash");
        let want = range(g.muzzle_speed, g.gravity, g.height_upper, deg);
        assert!((got - want).abs() < want * 0.01 + 2.0, "{deg} degrees: {got} m, want {want}");
        if deg >= 3.0 {
            assert!(steps as f32 * DT > 2.0, "{deg} degrees: {steps} steps in the air");
        }
    }
}

#[test]
fn a_short_shot_splashes_and_a_laid_shot_holes_her() {
    let world = still(false);
    let (short, _) = shoot(world.clone(), -1.0);
    assert!(splash_range(&short).is_some());
    assert!(!short.iter().any(|e| matches!(e, Event::Hit { .. })));

    // Walk the elevation up from short until a shot hits: the first hit comes
    // near the elevation the flat-sea range gives for her distance.
    let g = world.tuning.gunnery.clone();
    let dist = world.ships[1].pos.distance(world.ships[0].pos) - world.tuning.ship.hull_beam / 2.0;
    let mut first = None;
    for hundredths in 0..500 {
        let deg = hundredths as f32 / 100.0;
        let (events, _) = shoot(world.clone(), deg);
        if let Some(Event::Hit { up, .. }) = events.iter().find(|e| matches!(e, Event::Hit { .. })) {
            assert!(*up >= 0.0 && *up <= world.tuning.ship.freeboard);
            assert!(splash_range(&events).is_none(), "a hit is not a splash too");
            first = Some(deg);
            break;
        }
    }
    let first = first.expect("some elevation hits her");
    let want = (0..400).map(|k| k as f32 / 100.0).find(|d| range(g.muzzle_speed, g.gravity, g.height_upper, *d) >= dist - 15.0);
    let want = want.expect("in range");
    assert!((first - want).abs() < 0.3, "first hit at {first} degrees, the textbook says about {want}");
}

#[test]
fn enough_hits_make_her_strike() {
    let mut world = still(false);
    let need = world.tuning.ship.hits_to_strike;
    for _ in 0..need - 1 {
        world.ships[1].hits += 1;
    }
    // Find a laid elevation, then fire it.
    let deg = (0..500).map(|h| h as f32 / 100.0).find(|d| {
        let (events, _) = shoot(world.clone(), *d);
        events.iter().any(|e| matches!(e, Event::Hit { .. }))
    });
    let (events, _) = shoot(world.clone(), deg.expect("a hit"));
    assert!(events.iter().any(|e| matches!(e, Event::Struck { .. })));
}

#[test]
fn a_gun_must_reload_before_she_fires_again() {
    let mut world = still(true);
    let fired = |events: &[Event]| events.iter().filter(|e| matches!(e, Event::Fired { .. })).count();
    assert_eq!(fired(&press(&mut world, A)), 1);
    assert_eq!(fired(&press(&mut world, A)), 0, "still loading");
    let reload = (world.tuning.gunnery.reload * 60.0) as u32;
    hold(&mut world, Input::NONE, reload);
    assert_eq!(fired(&press(&mut world, A)), 1);
}

#[test]
fn the_roll_changes_the_range() {
    let mut rolling = still(true);
    rolling.tuning.ship.roll_deg = 3.0;
    let period = (rolling.tuning.ship.roll_period * 60.0) as u64;
    // A quarter roll apart: the port side up, then level.
    let mut up = rolling.clone();
    while up.own_ship().roll(up.tick + 1, &up.tuning) < angle::rad(2.9) {
        step(&mut up, Input::NONE);
    }
    let mut level = up.clone();
    hold(&mut level, Input::NONE, (period / 4) as u32);
    let (a, _) = shoot(up, 3.0);
    let (b, _) = shoot(level, 3.0);
    let (ra, rb) = (splash_range(&a).unwrap(), splash_range(&b).unwrap());
    assert!(ra > rb + 100.0, "fired on the up-roll {ra} m, level {rb} m");
}
