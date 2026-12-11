//! The guns: where each stands, how she is aimed, firing, reloading, and the
//! flight of a shell in three axes until it strikes a hull or the sea.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::angle::{self, FRAC_PI_2};
use crate::crew::{self, Deck};
use crate::sailing::Ship;
use crate::space::{self, V3};
use crate::tuning::Tuning;
use crate::{Event, World};

/// Guns a ship has: 3 a side on each of two decks.
pub const GUNS: u32 = 12;
/// The guns' places fore and aft, metres from her middle: aft, waist, fore.
pub const SLOT_X: [f32; 3] = [-10.78, 0.0, 7.85];

/// Port or starboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Board {
    Port,
    Starboard,
}

impl Board {
    /// −1 for port, +1 for starboard: the sign of her local y on that side.
    pub fn sign(self) -> f32 {
        match self {
            Board::Port => -1.0,
            Board::Starboard => 1.0,
        }
    }

    /// The relative bearing of this side's beam.
    pub fn beam(self) -> f32 {
        self.sign() * FRAC_PI_2
    }
}

/// Where a gun is: which deck, which side, which slot fore and aft.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mount {
    pub deck: Deck,
    pub board: Board,
    pub slot: u32,
}

/// Gun `i`'s mount: 0..6 the upper deck, 6..12 the lower; in each, 3 port then
/// 3 starboard, each aft to fore.
pub fn mount(i: u32) -> Mount {
    Mount {
        deck: if i < 6 { Deck::Upper } else { Deck::Lower },
        board: if i % 6 < 3 { Board::Port } else { Board::Starboard },
        slot: i % 3,
    }
}

/// The gun at a mount.
pub fn gun_index(deck: Deck, board: Board, slot: u32) -> u32 {
    let d = match deck {
        Deck::Upper => 0,
        Deck::Lower => 6,
    };
    let b = match board {
        Board::Port => 0,
        Board::Starboard => 3,
    };
    d + b + slot
}

/// A gun's state.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Gun {
    /// Bearing off her beam, radians, + to the right on the gun view's screen:
    /// toward the bow to port, toward the stern to starboard.
    pub train: f32,
    /// Radians above the deck's level.
    pub elevation: f32,
    /// Steps until loaded; 0 is loaded.
    pub reload: u32,
    /// The tick she last fired, for her flash and smoke.
    pub fired_at: Option<u64>,
    /// How far off her AI crew will lay her for the next shot, radians of
    /// train and of elevation: drawn afresh after each shot.
    pub error_train: f32,
    pub error_elev: f32,
}

/// A gun's bearing from the bow, radians.
pub fn bearing(i: u32, gun: &Gun) -> f32 {
    angle::wrap(mount(i).board.beam() + gun.train)
}

/// Where gun `i`'s muzzle is in her own frame, metres, and its height.
pub fn muzzle_local(i: u32, tuning: &Tuning) -> (Vec2, f32) {
    let m = mount(i);
    let x = SLOT_X[m.slot as usize];
    let y = m.board.sign() * (crew::hull_half_width(x) + 1.0);
    let z = match m.deck {
        Deck::Upper => tuning.gunnery.height_upper,
        Deck::Lower => tuning.gunnery.height_lower,
    };
    (vec2(x, y), z)
}

/// The roll as gun `i` feels it: + raises her muzzle. A heel to starboard
/// lifts the port side.
pub fn roll_on(i: u32, roll: f32) -> f32 {
    -mount(i).board.sign() * roll
}

/// A shell in flight.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shell {
    pub id: u32,
    /// The ship that fired it, which it cannot hit.
    pub from_ship: u32,
    pub from: V3,
    pub pos: V3,
    pub vel: V3,
    /// The tick it left the muzzle.
    pub fired_at: u64,
}

/// What a shell will do from a muzzle: its start and velocity.
pub fn launch(ship: &Ship, i: u32, roll: f32, tuning: &Tuning) -> (V3, V3) {
    let gun = &ship.guns[i as usize];
    let (local, z) = muzzle_local(i, tuning);
    let p = space::to_world(local, ship.pos, ship.heading);
    let e = gun.elevation + roll_on(i, roll);
    let (se, ce) = trig::sin_cos(e);
    let dir = Vec2::from_angle(ship.heading + bearing(i, gun));
    let v = tuning.gunnery.muzzle_speed;
    let flat = dir * (v * ce) + ship.velocity();
    (V3::new(p.x, p.y, z), V3::new(flat.x, flat.y, v * se))
}

/// Fires gun `i` of ship `ship_index` if she is loaded. Returns the shell's id.
pub fn fire(world: &mut World, ship_index: usize, i: u32, events: &mut Vec<Event>) -> Option<u32> {
    let tick = world.tick;
    let ship = &world.ships[ship_index];
    if ship.guns[i as usize].reload > 0 || ship.struck {
        return None;
    }
    let roll = ship.roll(tick, &world.tuning);
    let (pos, vel) = launch(ship, i, roll, &world.tuning);
    let id = world.ids.next_id();
    let ship_id = ship.id;
    world.shells.push(Shell { id, from_ship: ship_id, from: pos, pos, vel, fired_at: tick });
    let reload = (world.tuning.gunnery.reload * 60.0).round().max(1.0) as u32;
    let gun = &mut world.ships[ship_index].guns[i as usize];
    gun.reload = reload;
    gun.fired_at = Some(tick);
    let effect = world.ids.next_id();
    world.effects.push(Effect { id: effect, kind: EffectKind::Muzzle, pos, ship: ship_id, start: tick });
    events.push(Event::Fired { ship: ship_id, gun: i, shell: id });
    Some(id)
}

/// Every gun of a ship counts down to loaded.
pub fn reload(ship: &mut Ship, _tuning: &Tuning) {
    for gun in &mut ship.guns {
        gun.reload = gun.reload.saturating_sub(1);
    }
}

/// One step of a shell under gravity, exact for a constant pull: the same
/// numbers whatever the step.
pub fn ballistic_step(pos: V3, vel: V3, gravity: f32) -> (V3, V3) {
    let next = V3::new(
        pos.x + vel.x * DT,
        pos.y + vel.y * DT,
        pos.z + vel.z * DT - 0.5 * gravity * DT * DT,
    );
    (next, V3::new(vel.x, vel.y, vel.z - gravity * DT))
}

/// Where along the segment `a`..`b`, 0 to 1, it first enters the box of a hull
/// at `pos` heading `heading`, if it does. The box is the hull's length and
/// beam, from the sea to her freeboard.
pub fn hull_entry(a: V3, b: V3, pos: Vec2, heading: f32, tuning: &Tuning) -> Option<f32> {
    let t = &tuning.ship;
    let la = space::to_local(a.flat(), pos, heading);
    let lb = space::to_local(b.flat(), pos, heading);
    let lo = [-t.hull_length / 2.0, -t.hull_beam / 2.0, 0.0];
    let hi = [t.hull_length / 2.0, t.hull_beam / 2.0, t.freeboard];
    let p0 = [la.x, la.y, a.z];
    let d = [lb.x - la.x, lb.y - la.y, b.z - a.z];
    let (mut enter, mut exit) = (0.0f32, 1.0f32);
    for k in 0..3 {
        if d[k].abs() < 1e-9 {
            if p0[k] < lo[k] || p0[k] > hi[k] {
                return None;
            }
        } else {
            let (t0, t1) = ((lo[k] - p0[k]) / d[k], (hi[k] - p0[k]) / d[k]);
            let (near, far) = if t0 < t1 { (t0, t1) } else { (t1, t0) };
            enter = enter.max(near);
            exit = exit.min(far);
            if enter > exit {
                return None;
            }
        }
    }
    Some(enter)
}

/// Moves every shell a step. A shell that enters a hull hits it; one that
/// reaches the sea first splashes.
pub fn fly_shells(world: &mut World, events: &mut Vec<Event>) {
    let tick = world.tick;
    let life = (world.tuning.gunnery.shell_life * 60.0) as u64;
    let gravity = world.tuning.gunnery.gravity;
    let mut shells = std::mem::take(&mut world.shells);
    shells.retain_mut(|shell| {
        let (next, vel) = ballistic_step(shell.pos, shell.vel, gravity);
        // The first thing the segment meets: a hull, by ship order on a tie, or the sea.
        let mut best: Option<(f32, usize)> = None;
        for (k, ship) in world.ships.iter().enumerate() {
            if ship.id == shell.from_ship {
                continue;
            }
            if let Some(t) = hull_entry(shell.pos, next, ship.pos, ship.heading, &world.tuning)
                && best.is_none_or(|(bt, _)| t < bt)
            {
                best = Some((t, k));
            }
        }
        let water = if next.z <= 0.0 { Some(shell.pos.z / (shell.pos.z - next.z).max(1e-9)) } else { None };
        let lerp = |t: f32| shell.pos.plus(V3::new(next.x - shell.pos.x, next.y - shell.pos.y, next.z - shell.pos.z).scale(t));
        match (best, water) {
            (Some((t, k)), w) if w.is_none_or(|w| t <= w) => {
                let at = lerp(t);
                hit(world, k, shell.id, at, tick, events);
                false
            }
            (_, Some(w)) => {
                let at = lerp(w);
                let at = V3::new(at.x, at.y, 0.0);
                let range = at.flat().distance(shell.from.flat());
                let id = world.ids.next_id();
                world.effects.push(Effect { id, kind: EffectKind::Splash, pos: at, ship: shell.from_ship, start: tick });
                events.push(Event::Splash { shell: shell.id, x: at.x, y: at.y, range });
                false
            }
            _ => {
                shell.pos = next;
                shell.vel = vel;
                tick.saturating_sub(shell.fired_at) < life
            }
        }
    });
    world.shells = shells;
}

/// A shell strikes ship `k` at `at`.
fn hit(world: &mut World, k: usize, shell: u32, at: V3, tick: u64, events: &mut Vec<Event>) {
    let strike = world.tuning.ship.hits_to_strike;
    let ship = &mut world.ships[k];
    let local = space::to_local(at.flat(), ship.pos, ship.heading);
    ship.hits += 1;
    let ship_id = ship.id;
    events.push(Event::Hit { shell, ship: ship_id, along: local.x, up: at.z });
    let struck_now = !ship.struck && ship.hits >= strike;
    if struck_now {
        ship.struck = true;
        events.push(Event::Struck { ship: ship_id });
    }
    let id = world.ids.next_id();
    world.effects.push(Effect { id, kind: EffectKind::Hit, pos: at, ship: ship_id, start: tick });
}

/// What a passing effect is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectKind {
    /// A gun's flash and smoke, at her muzzle.
    Muzzle,
    /// A shell in the sea.
    Splash,
    /// A shell in a hull: splinters and smoke.
    Hit,
}

/// A flash, splash or hit, drawn from its start until it ends.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    pub id: u32,
    pub kind: EffectKind,
    pub pos: V3,
    /// The ship it belongs to: the gun's, or the one hit.
    pub ship: u32,
    pub start: u64,
}

impl Effect {
    /// How many steps it lasts.
    pub fn life(&self) -> u64 {
        match self.kind {
            EffectKind::Muzzle => 60,
            EffectKind::Splash => 36,
            EffectKind::Hit => 48,
        }
    }

    pub fn age(&self, now: u64) -> u64 {
        now.saturating_sub(self.start)
    }

    pub fn finished(&self, now: u64) -> bool {
        self.age(now) >= self.life()
    }
}
