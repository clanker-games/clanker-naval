//! Whole battles, headless at `start = "helm"`: the two ships fight it out
//! with nobody at a gun, and each ends struck by hits or sunk by water.

mod common;

use common::*;
use engine::prelude::*;
use naval::damage;
use naval::gun_crews;
use naval::gunnery::Shot;
use naval::sailing::Side;
use naval::{Event, Tuning, World};

/// How a battle ended for one ship.
#[derive(Clone, Copy, Debug, Default)]
struct Fate {
    struck: bool,
    foundered: bool,
    hits: u32,
    leaks_sprung: u32,
    water: f32,
}

#[derive(Clone, Copy, Debug)]
struct Battle {
    seconds: f32,
    ours: Fate,
    hers: Fate,
}

/// A battle at `start = "helm"` with seed `seed`, our crews firing or not,
/// for at most `seconds`.
fn battle(seed: u64, ours_fire: bool, seconds: f32, change: impl FnOnce(&mut Tuning)) -> Battle {
    let mut tuning = Tuning { start: "helm".to_string(), ..Tuning::default() };
    change(&mut tuning);
    let mut world = World::new(seed, tuning);
    if ours_fire {
        press(&mut world, A);
    }
    let mut fates = [Fate::default(); 2];
    let ids = [world.ships[0].id, world.ships[1].id];
    let steps = (seconds * 60.0) as u32;
    for _ in 0..steps {
        for e in step(&mut world, Input::NONE) {
            for (k, id) in ids.iter().enumerate() {
                match e {
                    Event::Holed { ship, .. } if ship == *id => fates[k].leaks_sprung += 1,
                    Event::Foundered { ship } if ship == *id => fates[k].foundered = true,
                    _ => {}
                }
            }
        }
        if world.ships.iter().any(|s| s.struck) {
            break;
        }
    }
    for (k, fate) in fates.iter_mut().enumerate() {
        let ship = &world.ships[k];
        fate.struck = ship.struck;
        fate.hits = ship.hits;
        fate.water = damage::water(ship);
    }
    Battle { seconds: world.tick as f32 / 60.0, ours: fates[0], hers: fates[1] }
}

/// Prints the five battles each way, for tuning: `cargo test --test battles
/// -- --ignored --nocapture`.
#[test]
#[ignore]
fn report() {
    for ours_fire in [true, false] {
        println!("our crews {}", if ours_fire { "firing" } else { "holding fire" });
        for seed in 1..=5 {
            let b = battle(seed, ours_fire, 400.0, |_| {});
            println!("  seed {seed}: {:.0} s  ours {:?}  hers {:?}", b.seconds, b.ours, b.hers);
        }
    }
}


#[test]
fn the_battle_is_time_played_until_a_ship_strikes() {
    // Our crews fire and she strikes; they hold their fire and we do.
    for ours_fire in [true, false] {
        let mut world = world("helm");
        if ours_fire {
            press(&mut world, A);
        }
        for _ in 0..60 * 400 {
            if world.ships.iter().any(|s| s.struck) {
                break;
            }
            assert!(world.in_play(0), "step {}: the battle goes on", world.tick);
            step(&mut world, Input::NONE);
        }
        assert_eq!((world.ships[0].struck, world.ships[1].struck), (!ours_fire, ours_fire));
        // The banner stays, whatever the crew still does under it.
        assert!(!world.in_play(0));
        hold(&mut world, RIGHT, 120);
        assert!(!world.in_play(0));
    }
}

#[test]
fn her_crews_aim_round_shot_at_our_waterline_and_ours_aim_higher() {
    let t = Tuning::default();
    let theirs = gun_crews::aim_height(Side::Theirs, Shot::Round, &t);
    assert_eq!(theirs, t.enemy.aim_height);
    assert!(theirs < t.damage.waterline, "she aims at {theirs} m, above the {} m waterline", t.damage.waterline);
    assert_eq!(gun_crews::aim_height(Side::Ours, Shot::Round, &t), t.crew.aim_height);
    // Chain goes into the rigging whoever fires it.
    assert_eq!(gun_crews::aim_height(Side::Theirs, Shot::Chain, &t), t.crew.chain_aim_height);
}

#[test]
fn laid_true_at_our_waterline_her_round_shot_holes_us() {
    // Her crews lay without error and fire round shot only, nobody rolls.
    let mut world = World::new(1, Tuning {
        start: "helm".to_string(),
        ..Tuning::default()
    });
    world.tuning.enemy.error_train_deg = 0.0;
    world.tuning.enemy.error_elev_deg = 0.0;
    world.tuning.enemy.chain_range = 0.0;
    world.tuning.enemy.grape_range = 0.0;
    world.tuning.ship.roll_deg = 0.0;
    for gun in &mut world.ships[1].guns {
        gun.error_train = 0.0;
        gun.error_elev = 0.0;
    }
    let us = world.ships[0].id;
    let events = hold(&mut world, Input::NONE, 60 * 30);
    let ups: Vec<f32> = events
        .iter()
        .filter_map(|e| match e {
            Event::Hit { ship, up, shot: Shot::Round, .. } if *ship == us => Some(*up),
            _ => None,
        })
        .collect();
    assert!(ups.len() >= 3, "only {} of her round shot struck us in 30 s", ups.len());
    let low = ups.iter().filter(|up| **up <= world.tuning.damage.waterline).count();
    assert!(low * 2 > ups.len(), "only {low} of {} hits were at the waterline: {ups:?}", ups.len());
    let holed = events.iter().filter(|e| matches!(e, Event::Holed { ship, .. } if *ship == us)).count();
    assert!(holed > 0, "no leak from {} hits", ups.len());
}

#[test]
fn in_five_battles_her_shot_sinks_us_at_least_once() {
    // The battles M4 ran, our crews firing and holding fire: with her crews
    // aiming high no ship foundered in any of them.
    let mut sunk = 0;
    let mut leaks = 0;
    for ours_fire in [true, false] {
        for seed in 1..=5 {
            let b = battle(seed, ours_fire, 400.0, |_| {});
            assert!(b.ours.struck || b.hers.struck, "seed {seed}: nobody struck in {:.0} s", b.seconds);
            sunk += u32::from(b.ours.foundered) + u32::from(b.hers.foundered);
            leaks += b.ours.leaks_sprung;
        }
    }
    assert!(sunk >= 1, "no ship sank in ten battles");
    assert!(sunk < 10, "every battle ended in a sinking");
    assert!(leaks >= 40, "only {leaks} leaks sprung in us in ten battles");
}
