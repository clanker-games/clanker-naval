//! M4's damage and repair: leaks below the line that flood and list a ship,
//! the list shutting her low gun ports and moving her shot, founding, masts
//! shot away and jury-rigged, guns dismounted and remounted, and the work of
//! her repair parties and of a seat at a job or the pumps.

mod common;

use common::*;
use engine::prelude::*;
use naval::damage::{self, Job, MAST_X};
use naval::gun_crews::{self, Order};
use naval::gunnery::{self, Board, Shot};
use naval::{Deck, Event, Station, Tuning, World, angle};

/// The port waist gun manned, nothing moving, rolling or turning; she has no
/// gun crews, and neither ship has repair parties unless `parties`.
fn still(parties: u32) -> World {
    let mut world = world_with("port_gun", |t: &mut Tuning| {
        t.ship.roll_deg = 0.0;
        t.ship.turn_rate = 0.0;
        t.enemy.crews = 0;
        t.enemy.sail = 0;
        t.ship.parties = parties;
        t.enemy.parties = parties;
    });
    for ship in &mut world.ships {
        ship.sail = 0;
        ship.speed = 0.0;
    }
    world
}

/// Lays our gun 1 on her `aim` metres up her side with round shot, fires,
/// and runs until the shell is down.
fn fire_at(world: &mut World, aim: f32) -> Vec<Event> {
    let lay = gun_crews::lay_with(&world.ships[0], 1, &world.ships[1], Shot::Round, aim, &world.tuning).expect("a lay");
    let gun = &mut world.ships[0].guns[1];
    gun.train = lay.train;
    gun.elevation = lay.elevation;
    gun.reload = 0;
    let mut events = Vec::new();
    gunnery::fire(world, 0, 1, &mut events).expect("she fires");
    for _ in 0..600 {
        events.extend(step(world, Input::NONE));
        if world.shells.is_empty() {
            break;
        }
    }
    events
}

fn count(events: &[Event], f: impl Fn(&Event) -> bool) -> usize {
    events.iter().filter(|e| f(e)).count()
}

#[test]
fn a_shot_at_her_waterline_springs_a_leak_that_floods_and_lists_her() {
    let mut world = still(0);
    let her = world.ships[1].id;
    let events = fire_at(&mut world, 0.6);
    assert_eq!(count(&events, |e| matches!(e, Event::Holed { ship, .. } if *ship == her)), 1);
    assert_eq!(world.ships[1].hits, 1, "a leak is a hull hit too");
    let leak = world.ships[1].leaks[0];
    // We lie to her north, so the hole is in the side toward us.
    assert_eq!(leak.board, gun_crews::side_toward(&world.ships[1], world.ships[0].pos));

    // A shot higher up her side holes her and lets in no water.
    let events = fire_at(&mut world, 4.0);
    assert_eq!(count(&events, |e| matches!(e, Event::Holed { .. })), 0);
    assert_eq!(world.ships[1].leaks.len(), 1);

    // Her water rises on that side and she lists to it, and she slows.
    let t = world.tuning.clone();

    hold(&mut world, Input::NONE, 60 * 20);
    let ship = &world.ships[1];
    let w = damage::water(ship);
    let expected = 20.0 * (t.damage.leak_rate - t.damage.pump_rate);
    assert!((w - expected).abs() < 0.02, "water {w} after 20 s, not about {expected}");
    let list = damage::list(ship, &t);
    assert!(list.abs() > 0.0 && (list > 0.0) == (leak.board == Board::Starboard), "she lists {list} the wrong way");
    let mut sailing = ship.clone();
    sailing.sail = 2;
    let mut dry = sailing.clone();
    dry.water = [0.0; 2];
    assert!(naval::sailing::target_speed(&sailing, &t) < naval::sailing::target_speed(&dry, &t));
}

#[test]
fn her_list_is_in_her_roll_and_moves_where_her_shot_falls() {
    let mut world = still(0);
    let t = world.tuning.clone();
    let level = world.ships[0].roll(world.tick, &t);
    world.ships[0].water = [0.0, 0.25];
    let listed = world.ships[0].roll(world.tick, &t);
    assert!((listed - level - angle::rad(t.damage.list_deg * 0.25)).abs() < 1e-5);
    // Starboard down lifts our port guns: the same lay carries further.
    let range = |world: &mut World| {
        let gun = &mut world.ships[0].guns[1];
        gun.train = 0.0;
        gun.elevation = angle::rad(1.0);
        gun.reload = 0;
        world.ships[1].pos = vec2(0.0, 5000.0);
        let mut events = Vec::new();
        gunnery::fire(world, 0, 1, &mut events);
        for _ in 0..1200 {
            events.extend(step(world, Input::NONE));
        }
        events
            .iter()
            .find_map(|e| match e {
                Event::Splash { range, .. } => Some(*range),
                _ => None,
            })
            .expect("a splash")
    };
    let mut dry = still(0);
    let short = range(&mut dry);
    let long = range(&mut world);
    assert!(long > short + 50.0, "listed {long} m against level {short} m");
}

#[test]
fn a_hard_list_shuts_the_gun_deck_ports_on_the_low_side() {
    let mut world = still(0);
    let t = world.tuning.clone();
    let enough = (t.damage.awash_deg + 1.0) / t.damage.list_deg;
    world.ships[0].water = [enough, 0.0];
    let ship = &world.ships[0];
    let lower_port = gunnery::gun_index(Deck::Lower, Board::Port, 1);
    let lower_stbd = gunnery::gun_index(Deck::Lower, Board::Starboard, 1);
    let upper_port = gunnery::gun_index(Deck::Upper, Board::Port, 1);
    assert!(damage::awash(ship, lower_port, &t));
    assert!(!damage::awash(ship, lower_stbd, &t));
    assert!(!damage::awash(ship, upper_port, &t));
    let mut events = Vec::new();
    assert!(gunnery::fire(&mut world, 0, lower_port, &mut events).is_none(), "a shut port does not fire");
    assert!(gunnery::fire(&mut world, 0, upper_port, &mut events).is_some());
    // Less list, and the port opens.
    world.ships[0].water = [(t.damage.awash_deg - 1.0) / t.damage.list_deg, 0.0];
    assert!(!damage::awash(&world.ships[0], lower_port, &t));
}

#[test]
fn pumps_gain_on_the_water_a_seat_at_them_faster_and_too_much_founders_her() {
    let mut world = world_with("damaged", |t| {
        t.ship.parties = 0;
        t.enemy.crews = 0;
    });
    let t = world.tuning.clone();
    world.ships[0].leaks.clear();
    let start = damage::water(&world.ships[0]);
    hold(&mut world, Input::NONE, 60 * 10);
    let by_pumps = start - damage::water(&world.ships[0]);
    assert!((by_pumps - 10.0 * t.damage.pump_rate).abs() < 1e-3, "pumps took out {by_pumps}");

    // Seat 0 stands by the pumps on the gun deck in this start.
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::Pumping { seat: 0 })));
    assert_eq!(world.sailor(0).station, Some(Station::Pump));
    let before = damage::water(&world.ships[0]);
    hold(&mut world, Input::NONE, 60 * 10);
    let by_seat = before - damage::water(&world.ships[0]);
    let want = 10.0 * (t.damage.pump_rate + t.damage.pump_seat);
    assert!((by_seat - want).abs() < 1e-3, "pumps and a seat took out {by_seat}, not {want}");
    press(&mut world, B);
    assert_eq!(world.sailor(0).station, None);

    // A ship full of water founders and strikes.
    let mut world = still(0);
    world.ships[1].water = [0.6, 0.39];
    world.ships[1].leaks.push(damage::Leak { id: 999, along: 0.0, board: Board::Port, work: 0.0 });
    let events = hold(&mut world, Input::NONE, 60 * 5);
    let her = world.ships[1].id;
    assert!(events.iter().any(|e| matches!(e, Event::Foundered { ship } if *ship == her)));
    assert!(events.iter().any(|e| matches!(e, Event::Struck { ship } if *ship == her)));
    assert!(world.ships[1].struck);
}

#[test]
fn a_shot_beside_a_gun_dismounts_her_and_a_party_remounts_her() {
    let mut world = still(0);
    world.tuning.damage.gun_hit_chance = 1.0;
    let t = world.tuning.clone();
    // A shot into our port side at the waist gun's height, where seat 0 mans her.
    let local = vec2(gunnery::SLOT_X[1] + 0.5, -6.0);
    let mut events = Vec::new();
    damage::hull_hit(&mut world, 0, local, t.gunnery.height_upper, &mut events);
    assert!(events.iter().any(|e| matches!(e, Event::Dismounted { gun: 1, .. })));
    assert!(world.ships[0].guns[1].dismounted);
    assert_eq!(world.sailor(0).station, None, "her gun captain is thrown clear");
    assert!(events.iter().any(|e| matches!(e, Event::LeftStation { seat: 0 })));
    let mut no = Vec::new();
    assert!(gunnery::fire(&mut world, 0, 1, &mut no).is_none(), "a dismounted gun does not fire");
    // In reach she is a job, not a gun.
    let reach = naval::crew::in_reach(&world.ships[0], Deck::Upper, world.sailor(0).pos, t.deck.reach, &[]);
    assert_eq!(reach, Some(naval::crew::Reach::Mend(Job::Gun(1))));
    // The AI crews never fire her on the order.
    world.ships[0].order = Order::FireAsSheBears;
    world.ships[1].pos = world.ships[0].pos + vec2(0.0, -300.0);

    // A shot below the guns, or far from any, dismounts nothing.
    let mut events = Vec::new();
    damage::hull_hit(&mut world, 0, vec2(gunnery::SLOT_X[0] + 5.0, -6.0), t.gunnery.height_upper, &mut events);
    assert!(!events.iter().any(|e| matches!(e, Event::Dismounted { .. })));

    // One party remounts her in `remount_time`.
    world.ships[0].parties = 1;
    let frames = (t.damage.remount_time * 60.0).round() as u32;
    let events = hold(&mut world, Input::NONE, frames - 2);
    assert!(world.ships[0].guns[1].dismounted);
    assert!(!events.iter().any(|e| matches!(e, Event::Fired { gun: 1, ship: 1, .. })));
    let events = hold(&mut world, Input::NONE, 4);
    assert!(!world.ships[0].guns[1].dismounted);
    assert!(events.iter().any(|e| matches!(e, Event::Repaired { job: Job::Gun(1), .. })));
}

#[test]
fn chain_brings_a_mast_down_and_a_jury_rig_gives_back_part_of_it() {
    let mut world = still(0);
    let t = world.tuning.clone();
    let mut ship = world.ships[1].clone();
    let mut events = Vec::new();
    for _ in 0..t.damage.mast_cuts - 1 {
        damage::rigging_hit(&mut ship, MAST_X[1] + 1.0, &t, &mut events);
    }
    assert_eq!(ship.masts[1].cuts, t.damage.mast_cuts - 1);
    assert!(!ship.masts[1].down);
    damage::rigging_hit(&mut ship, MAST_X[1], &t, &mut events);
    assert!(events.iter().any(|e| matches!(e, Event::MastLost { mast: 1, .. })));
    assert!(ship.masts[1].down && ship.masts[1].wants_jury());
    let main = t.damage.mast_share[1];
    assert!((ship.sail_power(&t) - (1.0 - main)).abs() < 1e-5);
    // Chain aimed at the fallen main cuts the nearest mast standing.
    damage::rigging_hit(&mut ship, MAST_X[1], &t, &mut events);
    assert_eq!(ship.masts[0].cuts + ship.masts[2].cuts, 1);

    // Her parties jury-rig the main first, then splice the cut.
    world.ships[1] = ship;
    world.ships[1].parties = 1;
    assert_eq!(damage::jobs(&world.ships[1])[0], Job::Mast(1));
    let frames = (t.damage.jury_time * 60.0).round() as u32 + 2;
    let events = hold(&mut world, Input::NONE, frames);
    assert!(events.iter().any(|e| matches!(e, Event::Repaired { job: Job::Mast(1), .. })));
    assert!(world.ships[1].masts[1].jury);
    let cut = MAST_X.len() - 1 - usize::from(world.ships[1].masts[0].cuts == 1) * 2;
    let power = 1.0 - main + main * t.damage.jury_power - t.damage.mast_share[cut] * t.ship.rig_cut;
    assert!((world.ships[1].sail_power(&t) - power).abs() < 1e-4);
    hold(&mut world, Input::NONE, (t.damage.splice_time * 60.0).round() as u32 + 2);
    assert!(damage::jobs(&world.ships[1]).is_empty(), "everything mended: {:?}", world.ships[1].masts);
    assert!((world.ships[1].sail_power(&t) - (1.0 - main + main * t.damage.jury_power)).abs() < 1e-4);
}

#[test]
fn parties_take_the_worst_jobs_first_and_leave_a_seats_job_to_her() {
    let world = world_with("damaged", |t| t.ship.parties = 2);
    let own = &world.ships[0];
    let jobs = damage::jobs(own);
    // Three leaks, the fallen mizzen, the dismounted gun, the cut foremast.
    assert_eq!(jobs.len(), 6);
    assert!(matches!(jobs[0], Job::Leak(_)) && matches!(jobs[2], Job::Leak(_)));
    assert_eq!(jobs[3], Job::Mast(2));
    assert_eq!(jobs[4], Job::Gun(7));
    assert_eq!(jobs[5], Job::Mast(0));
    assert_eq!(damage::party_jobs(&world, 0), jobs[..2].to_vec());

    // Seat 0 walks to the first leak and plugs it; the parties take the next two.
    let mut world = world;
    let Some((Deck::Lower, at)) = damage::place(&world.ships[0], jobs[0]) else { panic!("a leak on the gun deck") };
    walk_to(&mut world, at);
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::Mending { seat: 0, job } if *job == jobs[0])), "{events:?}");
    assert_eq!(damage::party_jobs(&world, 0), jobs[1..3].to_vec());
}

#[test]
fn a_seat_plugs_a_leak_in_the_plug_time_and_steps_back_when_done() {
    let mut world = world_with("damaged", |t| {
        t.ship.parties = 0;
        t.enemy.crews = 0;
    });
    let t = world.tuning.clone();
    let job = damage::jobs(&world.ships[0])[0];
    let Some((_, at)) = damage::place(&world.ships[0], job) else { panic!("a place") };
    walk_to(&mut world, at);
    let start = world.tick;
    press(&mut world, A);
    assert_eq!(world.sailor(0).station, Some(Station::Mend(job)));
    let mut done = None;
    for _ in 0..60 * 30 {
        let events = step(&mut world, Input::NONE);
        if events.iter().any(|e| matches!(e, Event::Repaired { job: j, .. } if *j == job)) {
            done = Some(world.tick - start);
            assert!(events.iter().any(|e| matches!(e, Event::LeftStation { seat: 0 })));
            break;
        }
    }
    let took = done.expect("she plugged it") as f32 / 60.0;
    assert!((took - t.damage.plug_time).abs() < 0.1, "took {took} s");
    assert_eq!(world.sailor(0).station, None);
    assert_eq!(world.ships[0].leaks.len(), 2);

    // A party leaves her leak to her and takes another job; with none left it stands by.
    let mut world = world_with("damaged", |t| {
        t.ship.parties = 1;
        t.enemy.crews = 0;
    });
    let job = damage::jobs(&world.ships[0])[0];
    let Some((_, at)) = damage::place(&world.ships[0], job) else { panic!("a place") };
    walk_to(&mut world, at);
    press(&mut world, A);
    world.ships[0].leaks.retain(|l| Job::Leak(l.id) == job);
    world.ships[0].guns[7].dismounted = false;
    world.ships[0].masts = Default::default();
    assert!(damage::party_jobs(&world, 0).is_empty());
    let before = world.ships[0].leaks[0].work;
    step(&mut world, Input::NONE);
    let gained = world.ships[0].leaks[0].work - before;
    assert!((gained - 1.0 / 60.0).abs() < 1e-5, "she alone did {gained} s of work in a step");
}

#[test]
fn the_enemy_mends_by_the_same_rules() {
    let mut world = still(2);
    world.ships[1].leaks.push(damage::Leak { id: 77, along: 3.0, board: Board::Port, work: 0.0 });
    world.ships[1].guns[2].dismounted = true;
    let t = world.tuning.clone();
    let events = hold(&mut world, Input::NONE, (t.damage.remount_time * 60.0) as u32 + 5);
    assert!(events.iter().any(|e| matches!(e, Event::Repaired { job: Job::Leak(77), .. })));
    assert!(events.iter().any(|e| matches!(e, Event::Repaired { job: Job::Gun(2), .. })));
    assert!(world.ships[1].leaks.is_empty() && !world.ships[1].guns[2].dismounted);
}

#[test]
fn the_gun_deck_shows_leaks_the_pumps_and_the_parties_and_the_weather_deck_a_fallen_mast() {
    let mut world = world_with("damaged", |t| t.ship.parties = 2);
    let list = frame(&world);
    assert!(list.tagged("leak").count() > 0);
    assert!(list.tagged("pump").count() > 0);
    assert_eq!(sprites(&list, "party").len(), 2);
    assert!(!sprites(&list, "dismounted").is_empty());
    let texts: Vec<String> = list
        .commands()
        .iter()
        .filter_map(|c| match &c.op {
            Op::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert!(texts.iter().any(|s| s.starts_with("WATER 35%  LEAKS 3")), "{texts:?}");
    assert!(texts.iter().any(|s| s == "A MAN THE PUMPS"));
    // Up the ladder, the fallen mizzen lies over the side.
    walk_to(&mut world, naval::crew::LADDER);
    press(&mut world, A);
    assert_eq!(world.sailor(0).deck, Deck::Upper);
    let list = frame(&world);
    assert!(list.tagged("fallen").count() > 0);
}

#[test]
fn a_damaged_battle_plays_the_same_twice_and_restores() {
    let script = Script::parse_inline("right:30 a:2 wait:900 left:60 a:2 wait:900").expect("a valid inline script");
    let run = Run::<World>::new(7, Tuning { start: "damaged".into(), ..Tuning::default() }, script);
    assert!(check_determinism(&run).is_ok());
    assert!(check_restore(&run).is_ok());
}
