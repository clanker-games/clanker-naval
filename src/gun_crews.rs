//! The AI gun crews: every gun of the crew's ship that no seat mans is worked
//! by a crew of the computer's, under the same rules as a player. A crew trains
//! and elevates at the gun's own rates toward where the enemy will be, lays
//! with an error a real crew would make, and fires only on the captain's order,
//! which the seat at the helm gives.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::angle;
use crate::crew::Station;
use crate::gunnery::{self, GUNS, Gun};
use crate::sailing::{Ship, Side};
use crate::tuning::Tuning;
use crate::{Event, World};

/// The captain's order to the gun crews.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Order {
    /// Lay the guns on the enemy and wait.
    #[default]
    HoldFire,
    /// Fire each gun as she bears and is laid.
    FireAsSheBears,
}

impl Order {
    /// The other order: the helm's `a` switches between them.
    pub fn toggled(self) -> Order {
        match self {
            Order::HoldFire => Order::FireAsSheBears,
            Order::FireAsSheBears => Order::HoldFire,
        }
    }

    /// As the HUD shows it.
    pub fn name(self) -> &'static str {
        match self {
            Order::HoldFire => "HOLD FIRE",
            Order::FireAsSheBears => "FIRE AS SHE BEARS",
        }
    }
}

/// Where a gun must point to hit a ship: her train off the beam and her
/// elevation above the level, as if the ship did not roll. None when the target
/// is out of her range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lay {
    pub train: f32,
    pub elevation: f32,
    /// Whether the train is inside her arc: whether she bears.
    pub bears: bool,
}

/// The lay of gun `i` of `ship` on `target`, aimed at `aim_height` metres up
/// her side, leading her by her motion over the shell's time of flight. The
/// shell flies in a vacuum (no drag), so the elevation is the low root of the
/// textbook's equation, exact for the game's own ballistics.
pub fn lay(ship: &Ship, i: u32, target: &Ship, tuning: &Tuning) -> Option<Lay> {
    let g = &tuning.gunnery;
    let (local, z0) = gunnery::muzzle_local(i, tuning);
    let muzzle = crate::space::to_world(local, ship.pos, ship.heading);
    // In a frame that moves with our ship, the muzzle stands still and the
    // target moves at the difference of the two velocities.
    let rel_vel = target.velocity() - ship.velocity();
    let v = g.muzzle_speed;
    let gravity = g.gravity;
    let dz = tuning.crew.aim_height - z0;
    let mut t = 0.0;
    let mut solution = None;
    for _ in 0..3 {
        let aim = target.pos + rel_vel * t - muzzle;
        let d = aim.length().max(1.0);
        let v2 = v * v;
        let disc = v2 * v2 - gravity * (gravity * d * d + 2.0 * dz * v2);
        if disc < 0.0 {
            return None;
        }
        let elevation = trig::atan2(v2 - disc.sqrt(), gravity * d);
        t = d / (v * trig::cos(elevation)).max(1.0);
        let rel = angle::wrap(aim.angle() - ship.heading);
        let train = angle::wrap(rel - gunnery::mount(i).board.beam());
        solution = Some((train, elevation));
    }
    let (train, elevation) = solution?;
    let arc = angle::rad(g.arc_deg);
    Some(Lay { train, elevation, bears: train.abs() <= arc })
}

/// The ship a gun's crew lays on: the nearest of the other side that has not
/// struck.
fn target_of(world: &World) -> Option<usize> {
    let own = world.own_ship();
    world
        .ships
        .iter()
        .enumerate()
        .filter(|(_, ship)| ship.side == Side::Theirs && !ship.struck)
        .min_by(|a, b| a.1.pos.distance(own.pos).total_cmp(&b.1.pos.distance(own.pos)).then(a.0.cmp(&b.0)))
        .map(|(k, _)| k)
}

/// Whether a seat aboard mans gun `i` of the crew's ship.
pub fn manned_by_seat(world: &World, i: u32) -> bool {
    world.crew.iter().any(|s| s.aboard && s.station == Some(Station::Gun(i)))
}

/// One step of every AI gun crew of the crew's ship.
pub fn work(world: &mut World, events: &mut Vec<Event>) {
    let tick = world.tick;
    let target = target_of(world);
    let order = world.own_ship().order;
    let struck = world.own_ship().struck;
    let roll = world.own_ship().roll(tick, &world.tuning);
    for i in 0..GUNS {
        if manned_by_seat(world, i) {
            continue;
        }
        let lay = target.and_then(|k| lay(world.own_ship(), i, &world.ships[k], &world.tuning));
        let t = &world.tuning;
        let arc = angle::rad(t.gunnery.arc_deg);
        let (lo, hi) = (angle::rad(t.gunnery.elev_min_deg), angle::rad(t.gunnery.elev_max_deg));
        let gun = &world.ships[0].guns[i as usize];
        // Where she would point: on the target with her crew's error, the roll
        // taken out so the bore is right as the deck lifts and falls; or, with
        // nothing in her arc, run out level on the beam.
        let (want_train, want_elev) = match lay {
            Some(lay) if lay.bears => (
                (lay.train + gun.error_train).clamp(-arc, arc),
                (lay.elevation + gun.error_elev - gunnery::roll_on(i, roll)).clamp(lo, hi),
            ),
            _ => (0.0, 0.0),
        };
        let train_step = angle::rad(t.gunnery.train_rate) * DT;
        let elev_step = angle::rad(t.gunnery.elev_rate) * DT;
        let tolerance = angle::rad(t.crew.lay_tolerance_deg);
        let gun = &mut world.ships[0].guns[i as usize];
        gun.train += (want_train - gun.train).clamp(-train_step, train_step);
        gun.elevation += (want_elev - gun.elevation).clamp(-elev_step, elev_step);
        let laid = (gun.train - want_train).abs() <= tolerance && (gun.elevation - want_elev).abs() <= tolerance;
        let in_range = lay.is_some_and(|lay| lay.bears && lay.elevation - gunnery::roll_on(i, roll) <= hi);
        if order == Order::FireAsSheBears && !struck && gun.reload == 0 && laid && in_range {
            gunnery::fire(world, 0, i, events);
            new_error(world, i);
        }
    }
}

/// A crew's error for its next shot: a fresh draw each time she fires, as wide
/// as the tuning says.
fn new_error(world: &mut World, i: u32) {
    let train = angle::rad(world.tuning.crew.error_train_deg);
    let elev = angle::rad(world.tuning.crew.error_elev_deg);
    let (et, ee) = (spread(&mut world.rng, train), spread(&mut world.rng, elev));
    let gun: &mut Gun = &mut world.ships[0].guns[i as usize];
    gun.error_train = et;
    gun.error_elev = ee;
}

/// A draw from −`width` to `width`, or 0 for no width.
pub fn spread(rng: &mut Rng, width: f32) -> f32 {
    if width > 0.0 { rng.range_f32(-width, width) } else { 0.0 }
}
