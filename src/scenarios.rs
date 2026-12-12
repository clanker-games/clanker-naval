//! Where a match starts, by the tuning's `start`. Each one is the same sea and
//! the same two ships, with the crew put somewhere to look at one thing.

use engine::prelude::*;

use crate::angle;
use crate::crew::{Deck, HELM, Sailor, Station, gun_stand, muster_point};
use crate::gun_crews::{self, Order};
use crate::gunnery::{Board, GUNS, Gun, Shot};
use crate::sailing::{Ship, Side};
use crate::{SEATS, World};

/// The starts there are, for `start` in the tuning.
pub const STARTS: &[&str] = &["open_sea", "port_gun", "starboard_gun", "lower_gun", "target_forward", "helm", "damaged", "her_masts"];

/// Builds the start named `name` into a fresh world.
pub fn build(world: &mut World, name: &str) {
    // Our ship at the origin, bound east on a beam reach with the wind from the
    // north (as the tuning has it), under battle sails.
    let own = new_ship(world, Side::Ours, Vec2::ZERO, angle::from_compass(90.0), 1, 0);
    world.ships.push(own);

    // Where she is, off our ship, by the start: relative bearing from our bow
    // (radians, + to starboard) and distance in metres.
    let (bearing, dist, course) = match name {
        "starboard_gun" => (angle::FRAC_PI_2, 300.0, 90.0),
        "target_forward" => (angle::rad(-40.0), 420.0, 90.0),
        _ => (-angle::FRAC_PI_2, 300.0, 90.0),
    };
    let own = &world.ships[0];
    let at = own.pos + Vec2::from_angle(own.heading + bearing) * dist;
    let mut enemy = new_ship(world, Side::Theirs, at, angle::from_compass(course), world.tuning.enemy.sail, 157);
    // Her captain fires as she bears from the first.
    enemy.order = Order::FireAsSheBears;
    world.ships.push(enemy);

    // Each ship's gun crews at the guns of the side toward the other first.
    let (ours, theirs) = (world.ships[0].pos, world.ships[1].pos);
    gun_crews::station_crews(&mut world.ships[0], theirs);
    gun_crews::station_crews(&mut world.ships[1], ours);

    // A ship that has been in a fight: shot holes at her waterline on the side
    // toward her, water in her, a gun off its carriage and her mizzen gone.
    if name == "damaged" {
        for along in [-6.0f32, 4.0, 12.0] {
            let id = world.ids.next_id();
            world.ships[0].leaks.push(crate::damage::Leak { id, along, board: Board::Port, work: 0.0 });
        }
        let own = &mut world.ships[0];
        own.water = [0.3, 0.05];
        own.guns[7].dismounted = true;
        own.masts[2] = crate::damage::Mast { cuts: 0, down: true, jury: false, work: 0.0 };
        own.masts[0].cuts = 2;
        own.rigging = 2 + world.tuning.damage.mast_cuts;
    }

    // Her rigging after a fight, seen from the port waist gun: her foremast
    // over the side and a jury mast where her mizzen stood.
    if name == "her_masts" {
        let enemy = &mut world.ships[1];
        enemy.masts[0] = crate::damage::Mast { cuts: 0, down: true, jury: false, work: 0.0 };
        enemy.masts[2] = crate::damage::Mast { cuts: 0, down: true, jury: true, work: 0.0 };
    }

    // The crew: seat 0 on deck by the start; the others below until their
    // seats press a button.
    let (deck, station) = match name {
        "open_sea" => (Deck::Upper, None),
        "port_gun" | "target_forward" | "her_masts" => (Deck::Upper, Some(Station::Gun(1))),
        "starboard_gun" => (Deck::Upper, Some(Station::Gun(4))),
        "lower_gun" => (Deck::Lower, Some(Station::Gun(7))),
        "helm" => (Deck::Upper, Some(Station::Helm)),
        "damaged" => (Deck::Lower, None),
        other => panic!("no start called {other:?}; there are {STARTS:?}"),
    };
    for seat in 0..SEATS {
        let (deck, station) = if seat == 0 { (deck, station) } else { (Deck::Upper, None) };
        let pos = match station {
            Some(Station::Gun(i)) => gun_stand(i),
            Some(Station::Helm) => HELM,
            _ if seat == 0 && name == "damaged" => crate::damage::PUMP + vec2(1.0, 0.0),
            _ => muster_point(seat),
        };
        world.crew.push(Sailor { seat, aboard: seat == 0, deck, pos, facing: 0.0, stride: 0, station });
    }
}

fn new_ship(world: &mut World, side: Side, pos: Vec2, heading: f32, sail: u8, roll_phase: u32) -> Ship {
    let id = world.ids.next_id();
    let mut ship = Ship {
        id,
        side,
        pos,
        heading,
        speed: 0.0,
        rudder: 0.0,
        sail,
        log: 0.0,
        roll_phase,
        hits: 0,
        struck: false,
        rigging: 0,
        grape: 0,
        crews: match side {
            Side::Ours => world.tuning.ship.crews,
            Side::Theirs => world.tuning.enemy.crews,
        },
        engaged: Board::Port,
        scars: Vec::new(),
        leaks: Vec::new(),
        water: [0.0; 2],
        masts: Default::default(),
        parties: match side {
            Side::Ours => world.tuning.ship.parties,
            Side::Theirs => world.tuning.enemy.parties,
        },
        guns: Vec::new(),
        order: Order::HoldFire,
        shot: Shot::Round,
    };
    // Each gun's crew starts with an error of its own, as after a shot.
    let t = &world.tuning;
    let (et, ee) = match side {
        Side::Ours => (t.crew.error_train_deg, t.crew.error_elev_deg),
        Side::Theirs => (t.enemy.error_train_deg, t.enemy.error_elev_deg),
    };
    let (et, ee) = (angle::rad(et), angle::rad(ee));
    for _ in 0..GUNS {
        let error_train = gun_crews::spread(&mut world.rng, et);
        let error_elev = gun_crews::spread(&mut world.rng, ee);
        ship.guns.push(Gun { error_train, error_elev, ..Gun::default() });
    }
    ship.speed = crate::sailing::target_speed(&ship, &world.tuning);
    ship
}
