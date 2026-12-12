//! The gun crews: every ship's guns are worked by a pool of crews of the
//! computer's, under the same rules as a player. A crew trains and elevates at
//! the gun's own rates toward where the enemy will be, lays with an error a
//! real crew would make, and fires on her captain's order. On the crew's ship
//! the seat at the helm gives that order and names the shot, and a seat that
//! mans a gun works her himself. The computer's captain fires as she bears and
//! picks her shot by range.
//!
//! A ship's pool may be smaller than her guns: the crews stand at the guns of
//! the side she fights, and cross to the other side, which takes time, when
//! the fight does. Grape kills crews; a gun with none is silent.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::angle;
use crate::crew::{Deck, Station};
use crate::gunnery::{self, Board, GUNS, Gun, GunCrew, SLOT_X, Shot};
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

/// The lay of gun `i` of `ship` on `target` with round shot, aimed at the
/// crews' `aim_height` up her side.
pub fn lay(ship: &Ship, i: u32, target: &Ship, tuning: &Tuning) -> Option<Lay> {
    lay_with(ship, i, target, Shot::Round, tuning.crew.aim_height, tuning)
}

/// The lay of gun `i` of `ship` on `target` with `shot`, aimed `aim_height`
/// metres up, leading her by her motion over the shell's time of flight. The
/// shell flies in a vacuum (no drag), so the elevation is the low root of the
/// textbook's equation, exact for the game's own ballistics.
pub fn lay_with(ship: &Ship, i: u32, target: &Ship, shot: Shot, aim_height: f32, tuning: &Tuning) -> Option<Lay> {
    let g = &tuning.gunnery;
    let (local, z0) = gunnery::muzzle_local(i, tuning);
    let muzzle = crate::space::to_world(local, ship.pos, ship.heading);
    // In a frame that moves with our ship, the muzzle stands still and the
    // target moves at the difference of the two velocities.
    let rel_vel = target.velocity() - ship.velocity();
    let v = shot.speed(tuning);
    let gravity = g.gravity;
    let dz = aim_height - z0;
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

/// How high up her target's side a ship's crews aim `shot`, metres above the
/// sea: chain into the rigging; round and grape at the side's `aim_height`.
pub fn aim_height(side: Side, shot: Shot, tuning: &Tuning) -> f32 {
    match (shot, side) {
        (Shot::Chain, _) => tuning.crew.chain_aim_height,
        (_, Side::Ours) => tuning.crew.aim_height,
        (_, Side::Theirs) => tuning.enemy.aim_height,
    }
}

/// The ship ship `k`'s crews lay on: the nearest of the other side that has
/// not struck.
pub fn target_of(world: &World, k: usize) -> Option<usize> {
    let me = &world.ships[k];
    world
        .ships
        .iter()
        .enumerate()
        .filter(|(_, ship)| ship.side != me.side && !ship.struck)
        .min_by(|a, b| a.1.pos.distance(me.pos).total_cmp(&b.1.pos.distance(me.pos)).then(a.0.cmp(&b.0)))
        .map(|(k, _)| k)
}

/// Whether a seat aboard mans gun `i` of the crew's ship.
pub fn manned_by_seat(world: &World, i: u32) -> bool {
    world.crew.iter().any(|s| s.aboard && s.station == Some(Station::Gun(i)))
}

/// The side of a ship that faces a point.
pub fn side_toward(ship: &Ship, p: Vec2) -> Board {
    let rel = angle::wrap((p - ship.pos).angle() - ship.heading);
    if rel < 0.0 { Board::Port } else { Board::Starboard }
}

/// The other side.
pub fn other(board: Board) -> Board {
    match board {
        Board::Port => Board::Starboard,
        Board::Starboard => Board::Port,
    }
}

/// The guns of one side, in the order crews go to them: the weather deck's aft
/// to fore, then the gun deck's.
pub fn guns_of(board: Board) -> impl DoubleEndedIterator<Item = u32> {
    (0..GUNS).filter(move |i| gunnery::mount(*i).board == board)
}

/// How many of her crews are at a gun or on the way to one.
pub fn crews_at_guns(ship: &Ship) -> u32 {
    ship.guns.iter().filter(|g| g.crew.counts()).count() as u32
}

/// Her crews at the start: at the guns of the side toward `toward`, then the
/// other side's, as many as she has.
pub fn station_crews(ship: &mut Ship, toward: Vec2) {
    let engaged = side_toward(ship, toward);
    ship.engaged = engaged;
    let order: Vec<u32> = guns_of(engaged).chain(guns_of(other(engaged))).collect();
    for gun in &mut ship.guns {
        gun.crew = GunCrew::None;
    }
    for i in order.into_iter().take(ship.crews as usize) {
        ship.guns[i as usize].crew = GunCrew::Manned;
    }
}

/// Grape kills one of her crews: the one at the gun nearest where it struck,
/// on that side and deck, else the nearest at any gun, else one not at a gun.
/// Returns the gun that lost her crew.
pub fn lose_crew(ship: &mut Ship, local: Vec2, up: f32, tuning: &Tuning) -> Option<u32> {
    if ship.crews == 0 {
        return None;
    }
    ship.crews -= 1;
    if crews_at_guns(ship) <= ship.crews {
        // One of those not at a gun fell.
        return None;
    }
    let board = if local.y < 0.0 { Board::Port } else { Board::Starboard };
    let deck = if up >= tuning.gunnery.height_upper - 1.5 { Deck::Upper } else { Deck::Lower };
    let dist = |i: u32| (SLOT_X[gunnery::mount(i).slot as usize] - local.x).abs();
    let pick = |same_place: bool| {
        (0..GUNS)
            .filter(|i| ship.guns[*i as usize].crew.counts())
            .filter(|i| !same_place || (gunnery::mount(*i).board == board && gunnery::mount(*i).deck == deck))
            .min_by(|a, b| dist(*a).total_cmp(&dist(*b)).then(a.cmp(b)))
    };
    let gun = pick(true).or_else(|| pick(false))?;
    ship.guns[gun as usize].crew = GunCrew::None;
    Some(gun)
}

/// Her crews go to the side she fights. A crew not at a gun goes to an empty
/// gun of that side; then a crew from the other side crosses. The side changes
/// only when the target is well past her bow or stern, so a crew does not run
/// back and forth as she turns through it.
fn muster(world: &mut World, k: usize, target: Option<usize>, events: &mut Vec<Event>) {
    let tick = world.tick;
    let shift = (world.tuning.ship.shift_time * 60.0).round() as u64;
    let target_pos = target.map(|t| world.ships[t].pos);
    let ship = &mut world.ships[k];
    // Crews that reach their gun.
    for (i, gun) in ship.guns.iter_mut().enumerate() {
        if let GunCrew::Coming(at) = gun.crew
            && tick >= at
        {
            gun.crew = GunCrew::Manned;
            events.push(Event::CrewShifted { ship: ship.id, gun: i as u32 });
        }
    }
    if let Some(p) = target_pos {
        let rel = angle::wrap((p - ship.pos).angle() - ship.heading);
        let off_beam = angle::wrap(rel - ship.engaged.beam()).abs();
        if off_beam > angle::rad(105.0) {
            ship.engaged = side_toward(ship, p);
        }
    }
    let engaged = ship.engaged;
    for i in guns_of(engaged) {
        if ship.guns[i as usize].crew.counts() {
            continue;
        }
        if crews_at_guns(ship) < ship.crews {
            ship.guns[i as usize].crew = GunCrew::Coming(tick + shift);
            continue;
        }
        // The crew of the other side's last gun crosses.
        let Some(from) = guns_of(other(engaged)).rev().find(|j| ship.guns[*j as usize].crew.counts()) else {
            break;
        };
        ship.guns[from as usize].crew = GunCrew::None;
        ship.guns[i as usize].crew = GunCrew::Coming(tick + shift);
    }
}

/// The shot the computer's captain has gun `i` load at `dist` metres: grape
/// close in, chain from the weather deck at middle range, round beyond.
pub fn enemy_shot(i: u32, dist: f32, tuning: &Tuning) -> Shot {
    let e = &tuning.enemy;
    if dist < e.grape_range {
        Shot::Grape
    } else if dist < e.chain_range && gunnery::mount(i).deck == Deck::Upper {
        Shot::Chain
    } else {
        Shot::Round
    }
}

/// One step of every ship's gun crews.
pub fn work(world: &mut World, events: &mut Vec<Event>) {
    for k in 0..world.ships.len() {
        work_ship(world, k, events);
    }
}

/// One step of ship `k`'s gun crews.
fn work_ship(world: &mut World, k: usize, events: &mut Vec<Event>) {
    if world.ships[k].struck {
        return;
    }
    let tick = world.tick;
    let target = target_of(world, k);
    muster(world, k, target, events);
    let ours = k == 0;
    let ship = &world.ships[k];
    let order = ship.order;
    let roll = ship.roll(tick, &world.tuning);
    let dist = target.map(|t| world.ships[t].pos.distance(ship.pos));
    for i in 0..GUNS {
        if ours && manned_by_seat(world, i) {
            continue;
        }
        if world.ships[k].guns[i as usize].crew != GunCrew::Manned || world.ships[k].guns[i as usize].dismounted {
            continue;
        }
        // The shot: the captain's on our ship, by range on hers. It goes in
        // when she next loads.
        let shot = match (ours, dist) {
            (true, _) => world.ships[k].shot,
            (false, Some(d)) => enemy_shot(i, d, &world.tuning),
            (false, None) => Shot::Round,
        };
        world.ships[k].guns[i as usize].next_shot = shot;
        let loaded = world.ships[k].guns[i as usize].shot;
        let t = &world.tuning;
        let aim = aim_height(world.ships[k].side, loaded, t);
        let lay = target.and_then(|j| lay_with(&world.ships[k], i, &world.ships[j], loaded, aim, t));
        let arc = angle::rad(t.gunnery.arc_deg);
        let (lo, hi) = (angle::rad(t.gunnery.elev_min_deg), angle::rad(t.gunnery.elev_max_deg));
        let gun = &world.ships[k].guns[i as usize];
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
        let gun = &mut world.ships[k].guns[i as usize];
        gun.train += (want_train - gun.train).clamp(-train_step, train_step);
        gun.elevation += (want_elev - gun.elevation).clamp(-elev_step, elev_step);
        let laid = (gun.train - want_train).abs() <= tolerance && (gun.elevation - want_elev).abs() <= tolerance;
        let in_range = lay.is_some_and(|lay| lay.bears && lay.elevation - gunnery::roll_on(i, roll) <= hi);
        if order == Order::FireAsSheBears && gun.reload == 0 && laid && in_range && gunnery::fire(world, k, i, events).is_some() {
            new_error(world, k, i);
        }
    }
}

/// A crew's error for its next shot: a fresh draw each time she fires, as wide
/// as the tuning says for her side.
fn new_error(world: &mut World, k: usize, i: u32) {
    let t = &world.tuning;
    let (train, elev) = match world.ships[k].side {
        Side::Ours => (t.crew.error_train_deg, t.crew.error_elev_deg),
        Side::Theirs => (t.enemy.error_train_deg, t.enemy.error_elev_deg),
    };
    let (train, elev) = (angle::rad(train), angle::rad(elev));
    let (et, ee) = (spread(&mut world.rng, train), spread(&mut world.rng, elev));
    let gun: &mut Gun = &mut world.ships[k].guns[i as usize];
    gun.error_train = et;
    gun.error_elev = ee;
}

/// A draw from −`width` to `width`, or 0 for no width.
pub fn spread(rng: &mut Rng, width: f32) -> f32 {
    if width > 0.0 { rng.range_f32(-width, width) } else { 0.0 }
}
