//! The enemy fights back: her crew pool works her guns under our rules, her
//! shot holes our hull until we strike, crews cross to the side she fights,
//! and chain and grape do what they do.

mod common;

use common::*;
use engine::prelude::*;
use naval::gun_crews::{self, Order};
use naval::gunnery::{self, Board, GunCrew, Shot};
use naval::{Event, Tuning, World};

const START: Input = Input { start: true, ..Input::NONE };

/// The port waist gun manned, nothing moving, rolling or turning, and with
/// `crews` gun crews aboard her.
fn still(crews: u32) -> World {
    let mut world = world_with("port_gun", |t: &mut Tuning| {
        t.ship.roll_deg = 0.0;
        t.ship.turn_rate = 0.0;
        t.enemy.crews = crews;
        t.enemy.sail = 0;
    });
    for ship in &mut world.ships {
        ship.sail = 0;
        ship.speed = 0.0;
    }
    world
}

/// Lays our gun 1 on her with `shot`, exactly, then fires it and runs until
/// every shell is down.
fn lay_and_fire(world: &mut World, shot: Shot) -> Vec<Event> {
    let aim = match shot {
        Shot::Chain => world.tuning.crew.chain_aim_height,
        _ => world.tuning.crew.aim_height,
    };
    let lay = gun_crews::lay_with(&world.ships[0], 1, &world.ships[1], shot, aim, &world.tuning).expect("a lay");
    assert!(lay.bears);
    let gun = &mut world.ships[0].guns[1];
    gun.train = lay.train;
    gun.elevation = lay.elevation;
    gun.shot = shot;
    gun.next_shot = shot;
    gun.reload = 0;
    let mut events = Vec::new();
    gunnery::fire(world, 0, 1, &mut events).expect("she fires");
    for _ in 0..1500 {
        events.extend(step(world, Input::NONE));
        if !world.shells.iter().any(|s| s.from_ship == world.ships[0].id) {
            break;
        }
    }
    events
}

fn fired_by(events: &[Event], ship: u32) -> usize {
    events.iter().filter(|e| matches!(e, Event::Fired { ship: s, .. } if *s == ship)).count()
}

fn hits_on(events: &[Event], ship: u32) -> usize {
    events.iter().filter(|e| matches!(e, Event::Hit { ship: s, .. } if *s == ship)).count()
}

#[test]
fn she_fires_back_and_her_shot_finds_us() {
    let mut world = world("helm");
    let (us, her) = (world.ships[0].id, world.ships[1].id);
    let events = hold(&mut world, Input::NONE, 60 * 60);
    assert!(fired_by(&events, her) >= 6, "she fired {} times in a minute", fired_by(&events, her));
    let hit = hits_on(&events, us)
        + events.iter().filter(|e| matches!(e, Event::Rigging { ship, .. } if *ship == us)).count();
    assert!(hit > 0, "nothing of hers struck us in a minute");
    assert_eq!(fired_by(&events, us), 0, "our crews hold their fire until ordered");
}

#[test]
fn a_ship_with_no_crews_never_fires() {
    let mut world = still(0);
    let events = hold(&mut world, Input::NONE, 60 * 30);
    assert_eq!(fired_by(&events, world.ships[1].id), 0);
}

#[test]
fn enough_hits_and_we_strike_and_our_guns_fall_silent() {
    let mut world = world("helm");
    let us = world.ships[0].id;
    world.ships[0].hits = world.tuning.ship.hits_to_strike - 1;
    world.ships[0].order = Order::FireAsSheBears;
    let mut struck = false;
    for _ in 0..60 * 120 {
        let events = step(&mut world, Input::NONE);
        if events.iter().any(|e| matches!(e, Event::Struck { ship } if *ship == us)) {
            struck = true;
            break;
        }
    }
    assert!(struck, "her shot never struck home");
    assert!(world.ships[0].struck);
    let after = hold(&mut world, Input::NONE, 60 * 20);
    assert_eq!(fired_by(&after, us), 0, "a struck ship's guns are silent");
    // A seat at a gun cannot fire her either.
    let mut events = Vec::new();
    assert!(gunnery::fire(&mut world, 0, 1, &mut events).is_none());
}

#[test]
fn her_crews_stand_at_the_side_she_fights_and_cross_when_we_cross_her() {
    let mut world = still(6);
    let manned = |w: &World, board: Board| {
        gun_crews::guns_of(board).filter(|i| w.ships[1].guns[*i as usize].crew == GunCrew::Manned).count()
    };
    let engaged = world.ships[1].engaged;
    let other = gun_crews::other(engaged);
    assert_eq!(manned(&world, engaged), 6);
    assert_eq!(manned(&world, other), 0);

    // Put our ship on her other side: mirror us across her heading.
    let (p, h) = (world.ships[1].pos, Vec2::from_angle(world.ships[1].heading));
    let d = world.ships[0].pos - p;
    world.ships[0].pos = p + h * (2.0 * d.dot(h)) - d;
    let shift = (world.tuning.ship.shift_time * 60.0).round() as u32;
    let events = hold(&mut world, Input::NONE, shift - 5);
    assert_eq!(world.ships[1].engaged, other);
    assert_eq!(manned(&world, engaged), 0, "the crews have left their guns");
    assert_eq!(manned(&world, other), 0, "and are still on their way");
    assert!(!events.iter().any(|e| matches!(e, Event::CrewShifted { .. })));
    assert_eq!(gun_crews::crews_at_guns(&world.ships[1]), 6);
    let events = hold(&mut world, Input::NONE, 10);
    assert_eq!(manned(&world, other), 6);
    assert_eq!(events.iter().filter(|e| matches!(e, Event::CrewShifted { .. })).count(), 6);
}

#[test]
fn twelve_crews_man_every_gun_of_both_sides() {
    let world = world("helm");
    assert_eq!(world.ships[0].crews, 12);
    assert!(world.ships[0].guns.iter().all(|g| g.crew == GunCrew::Manned));
}

#[test]
fn chain_flies_slower_and_cuts_her_rigging_and_her_sail_power() {
    let mut world = still(0);
    let g = world.tuning.gunnery.clone();
    let events = lay_and_fire(&mut world.clone(), Shot::Round);
    let round_speed = g.muzzle_speed;
    assert!(hits_on(&events, world.ships[1].id) == 1, "a laid round shot holes her hull");

    let events = lay_and_fire(&mut world, Shot::Chain);
    let fired = events.iter().find(|e| matches!(e, Event::Fired { shot: Shot::Chain, .. }));
    assert!(fired.is_some());
    assert!(events.iter().any(|e| matches!(e, Event::Rigging { .. })), "laid chain cuts her rigging");
    assert_eq!(world.ships[1].rigging, 1);
    assert_eq!(world.ships[1].hits, 0, "chain in the rigging does not hole her");
    assert!(Shot::Chain.speed(&world.tuning) < round_speed);

    let t = &world.tuning;
    let her = &mut world.ships[1];
    // One mast's rigging is cut once, and she loses that much of its share.
    let cut: Vec<usize> = (0..3).filter(|m| her.masts[*m].cuts == 1).collect();
    assert_eq!(cut.len(), 1, "one mast cut: {:?}", her.masts);
    let share = t.damage.mast_share[cut[0]];
    assert!((her.sail_power(t) - (1.0 - share * t.ship.rig_cut)).abs() < 1e-5);
    // Every mast gone by the board leaves her the floor.
    let whole_masts = her.masts;
    for mast in &mut her.masts {
        mast.down = true;
    }
    assert_eq!(her.sail_power(t), t.ship.rig_floor);
    her.sail = 2;
    let cut = naval::sailing::target_speed(her, t);
    her.masts = whole_masts;
    her.masts[cut_index(&whole_masts)].cuts = 0;
    let whole = naval::sailing::target_speed(her, t);
    assert!(cut < whole * (t.ship.rig_floor + 0.01));
}

#[test]
fn grape_spreads_into_balls_and_sweeps_her_crews_without_holing_her() {
    let mut world = still(6);
    let her = world.ships[1].id;
    let mut fired = 0;
    let mut balls_in = 0;
    let mut lost = 0;
    for _ in 0..4 {
        let events = lay_and_fire(&mut world, Shot::Grape);
        fired += events.iter().filter(|e| matches!(e, Event::Fired { shot: Shot::Grape, .. })).count();
        balls_in += events.iter().filter(|e| matches!(e, Event::Hit { ship, shot: Shot::Grape, .. } if *ship == her)).count();
        lost += events.iter().filter(|e| matches!(e, Event::CrewLost { ship, .. } if *ship == her)).count();
    }
    assert_eq!(fired, 4);
    let per = world.tuning.ship.grape_per_crew as usize;
    assert!(balls_in >= per, "only {balls_in} grape balls of 4 shots found her");
    assert_eq!(lost, (balls_in / per).min(6), "a crew lost each {per} balls, while she has any");
    assert_eq!(world.ships[1].crews, 6 - lost as u32);
    assert_eq!(world.ships[1].hits, 0, "grape does not hole her");
    assert!(gun_crews::crews_at_guns(&world.ships[1]) <= world.ships[1].crews);
}

fn cut_index(masts: &[naval::damage::Mast; 3]) -> usize {
    (0..3).find(|m| masts[*m].cuts > 0).unwrap_or(0)
}

#[test]
fn one_grape_shot_is_a_spread_of_balls() {
    let mut world = still(0);
    world.ships[0].guns[1].shot = Shot::Grape;
    let mut events = Vec::new();
    gunnery::fire(&mut world, 0, 1, &mut events);
    let n = world.tuning.gunnery.grape_balls as usize;
    assert_eq!(world.shells.len(), n);
    let first = world.shells[0].vel;
    assert!(world.shells.iter().any(|s| (s.vel.x - first.x).abs() > 0.01 || (s.vel.z - first.z).abs() > 0.01));
    assert_eq!(events.iter().filter(|e| matches!(e, Event::Fired { .. })).count(), 1);
}

#[test]
fn a_crew_lost_leaves_the_nearest_gun_on_that_side_silent() {
    let world = still(6);
    let mut ship = world.ships[1].clone();
    let t = &world.tuning;
    let engaged = ship.engaged;
    let side_y = engaged.sign();
    let gun = gun_crews::lose_crew(&mut ship, vec2(gunnery::SLOT_X[2], side_y), t.gunnery.height_upper, t);
    let gun = gun.expect("a gun lost her crew");
    assert_eq!(gunnery::mount(gun).board, engaged);
    assert_eq!(gunnery::mount(gun).slot, 2);
    assert_eq!(ship.guns[gun as usize].crew, GunCrew::None);
    assert_eq!(ship.crews, 5);
    // No crews left, no loss.
    ship.crews = 0;
    assert!(gun_crews::lose_crew(&mut ship, vec2(0.0, side_y), 0.0, t).is_none());
}

#[test]
fn the_computer_loads_grape_close_chain_from_her_weather_deck_and_round_far() {
    let t = Tuning::default();
    let upper = gunnery::gun_index(naval::Deck::Upper, Board::Port, 1);
    let lower = gunnery::gun_index(naval::Deck::Lower, Board::Port, 1);
    assert_eq!(gun_crews::enemy_shot(upper, t.enemy.grape_range - 10.0, &t), Shot::Grape);
    assert_eq!(gun_crews::enemy_shot(lower, t.enemy.grape_range - 10.0, &t), Shot::Grape);
    assert_eq!(gun_crews::enemy_shot(upper, t.enemy.chain_range - 10.0, &t), Shot::Chain);
    assert_eq!(gun_crews::enemy_shot(lower, t.enemy.chain_range - 10.0, &t), Shot::Round);
    assert_eq!(gun_crews::enemy_shot(upper, t.enemy.chain_range + 10.0, &t), Shot::Round);
}

#[test]
fn a_loaded_gun_draws_and_reloads_for_new_shot_but_a_loading_one_swaps_free() {
    let t = Tuning::default();
    let full = (t.gunnery.reload * 60.0).round() as u32;
    let mut gun = gunnery::Gun::default();
    assert!(!gunnery::choose_shot(&mut gun, Shot::Round, &t));
    assert!(gunnery::choose_shot(&mut gun, Shot::Chain, &t));
    assert_eq!((gun.shot, gun.next_shot, gun.reload), (Shot::Chain, Shot::Chain, full));
    gun.reload = 30;
    assert!(gunnery::choose_shot(&mut gun, Shot::Grape, &t));
    assert_eq!((gun.shot, gun.reload), (Shot::Grape, 30));
}

#[test]
fn start_at_a_gun_changes_her_shot_and_at_the_helm_the_ships() {
    let mut world = still(0);
    let events = press(&mut world, START);
    assert!(events.iter().any(|e| matches!(e, Event::ChoseShot { gun: Some(1), shot: Shot::Chain, .. })));
    assert_eq!(world.ships[0].guns[1].shot, Shot::Chain);

    let mut world = world_with("helm", |t| t.enemy.crews = 0);
    let events = press(&mut world, START);
    assert!(events.iter().any(|e| matches!(e, Event::ChoseShot { gun: None, shot: Shot::Chain, .. })));
    assert_eq!(world.ships[0].shot, Shot::Chain);
    // Her crews load it as each gun next loads.
    world.ships[0].order = Order::FireAsSheBears;
    hold(&mut world, Input::NONE, 10);
    assert!(world.ships[0].guns.iter().all(|g| g.next_shot == Shot::Chain));
}

#[test]
fn a_battle_plays_the_same_twice_and_restores() {
    let script = Script::parse_inline("a:2 wait:1500 right:20 wait:1500").expect("a valid inline script");
    let run = Run::<World>::new(5, Tuning { start: "helm".into(), ..Tuning::default() }, script);
    assert!(check_determinism(&run).is_ok());
    assert!(check_restore(&run).is_ok());
}
