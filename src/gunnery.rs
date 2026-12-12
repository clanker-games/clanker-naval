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

/// What a gun is loaded with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shot {
    /// One iron ball: holes her hull.
    #[default]
    Round,
    /// Two balls on a chain: slower, shorter, and it cuts her rigging.
    Chain,
    /// A bag of small balls that spread: sweeps her deck of gun crews.
    Grape,
}

impl Shot {
    /// The next in the order a gun captain or the captain cycles them.
    pub fn next(self) -> Shot {
        match self {
            Shot::Round => Shot::Chain,
            Shot::Chain => Shot::Grape,
            Shot::Grape => Shot::Round,
        }
    }

    /// As the HUD shows it.
    pub fn name(self) -> &'static str {
        match self {
            Shot::Round => "ROUND",
            Shot::Chain => "CHAIN",
            Shot::Grape => "GRAPE",
        }
    }

    /// Its muzzle speed, m/s.
    pub fn speed(self, tuning: &Tuning) -> f32 {
        let g = &tuning.gunnery;
        g.muzzle_speed
            * match self {
                Shot::Round => 1.0,
                Shot::Chain => g.chain_speed,
                Shot::Grape => g.grape_speed,
            }
    }
}

/// Whether a gun has a crew of her ship's pool, one on the way, or none. A
/// seat that mans a gun works her whatever this says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GunCrew {
    #[default]
    None,
    /// Crossing from another gun: at her on this tick.
    Coming(u64),
    Manned,
}

impl GunCrew {
    /// Whether a crew is at her or on the way: one of the pool counts for her.
    pub fn counts(self) -> bool {
        self != GunCrew::None
    }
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
    /// What is in her, or going in while she loads.
    pub shot: Shot,
    /// What goes in after she fires.
    pub next_shot: Shot,
    /// Her crew from the ship's pool.
    pub crew: GunCrew,
    /// Knocked off her carriage by a shot: she cannot fire till remounted,
    /// and the seconds of work done on that.
    pub dismounted: bool,
    pub mend: f32,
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
    pub shot: Shot,
}

/// What a shell will do from a muzzle: its start and velocity. `off_train`
/// and `off_elev` turn it off the bore, radians, as grape spreads.
pub fn launch(ship: &Ship, i: u32, roll: f32, shot: Shot, off_train: f32, off_elev: f32, tuning: &Tuning) -> (V3, V3) {
    let gun = &ship.guns[i as usize];
    let (local, z) = muzzle_local(i, tuning);
    let p = space::to_world(local, ship.pos, ship.heading);
    let e = gun.elevation + roll_on(i, roll) + off_elev;
    let (se, ce) = trig::sin_cos(e);
    let dir = Vec2::from_angle(ship.heading + bearing(i, gun) + off_train);
    let v = shot.speed(tuning);
    let flat = dir * (v * ce) + ship.velocity();
    (V3::new(p.x, p.y, z), V3::new(flat.x, flat.y, v * se))
}

/// Fires gun `i` of ship `ship_index` if she is loaded, with what is in her,
/// and her next shot goes in. Returns the first shell's id: grape is several.
pub fn fire(world: &mut World, ship_index: usize, i: u32, events: &mut Vec<Event>) -> Option<u32> {
    let tick = world.tick;
    let ship = &world.ships[ship_index];
    let gun = &ship.guns[i as usize];
    if gun.reload > 0 || ship.struck || !crate::damage::can_fire(ship, i, &world.tuning) {
        return None;
    }
    let shot = gun.shot;
    let roll = ship.roll(tick, &world.tuning);
    let ship_id = ship.id;
    let g = &world.tuning.gunnery;
    let (balls, spread) = match shot {
        Shot::Grape => (g.grape_balls.max(1), angle::rad(g.grape_spread_deg)),
        _ => (1, 0.0),
    };
    let mut first = None;
    let mut muzzle = V3::new(0.0, 0.0, 0.0);
    for _ in 0..balls {
        let (dt, de) = if spread > 0.0 {
            (world.rng.range_f32(-spread, spread), world.rng.range_f32(-spread, spread))
        } else {
            (0.0, 0.0)
        };
        let (pos, vel) = launch(&world.ships[ship_index], i, roll, shot, dt, de, &world.tuning);
        let id = world.ids.next_id();
        first.get_or_insert(id);
        muzzle = pos;
        world.shells.push(Shell { id, from_ship: ship_id, from: pos, pos, vel, fired_at: tick, shot });
    }
    let reload = (world.tuning.gunnery.reload * 60.0).round().max(1.0) as u32;
    let gun = &mut world.ships[ship_index].guns[i as usize];
    gun.reload = reload;
    gun.fired_at = Some(tick);
    gun.shot = gun.next_shot;
    let effect = world.ids.next_id();
    world.effects.push(Effect { id: effect, kind: EffectKind::Muzzle, pos: muzzle, ship: ship_id, start: tick });
    let id = first?;
    events.push(Event::Fired { ship: ship_id, gun: i, shell: id, shot });
    Some(id)
}

/// A gun captain or crew names the next shot. A gun loaded with another is
/// drawn and loaded afresh, a full reload; one loading takes the new shot in
/// her place at no cost. Returns whether anything changed.
pub fn choose_shot(gun: &mut Gun, shot: Shot, tuning: &Tuning) -> bool {
    if gun.next_shot == shot && gun.shot == shot {
        return false;
    }
    gun.next_shot = shot;
    if gun.shot != shot {
        if gun.reload == 0 {
            gun.reload = (tuning.gunnery.reload * 60.0).round().max(1.0) as u32;
        }
        gun.shot = shot;
    }
    true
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
    let lo = [-t.hull_length / 2.0, -t.hull_beam / 2.0, 0.0];
    let hi = [t.hull_length / 2.0, t.hull_beam / 2.0, t.freeboard];
    box_entry(a, b, pos, heading, lo, hi)
}

/// Where along the segment it first enters her rigging: the box above her
/// freeboard up to her mastheads.
pub fn rig_entry(a: V3, b: V3, pos: Vec2, heading: f32, tuning: &Tuning) -> Option<f32> {
    let t = &tuning.ship;
    let lo = [-t.rig_length / 2.0, -t.rig_beam / 2.0, t.freeboard];
    let hi = [t.rig_length / 2.0, t.rig_beam / 2.0, t.rig_height];
    box_entry(a, b, pos, heading, lo, hi)
}

/// Where along `a`..`b` it first enters a box in the frame of a ship at `pos`
/// heading `heading`, from `lo` to `hi` (along, across, up).
fn box_entry(a: V3, b: V3, pos: Vec2, heading: f32, lo: [f32; 3], hi: [f32; 3]) -> Option<f32> {
    let la = space::to_local(a.flat(), pos, heading);
    let lb = space::to_local(b.flat(), pos, heading);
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
        // Chain shot can also meet her rigging, which round and grape pass.
        let mut best: Option<(f32, usize, Part)> = None;
        for (k, ship) in world.ships.iter().enumerate() {
            if ship.id == shell.from_ship {
                continue;
            }
            let hull = hull_entry(shell.pos, next, ship.pos, ship.heading, &world.tuning).map(|t| (t, Part::Hull));
            let rig = if shell.shot == Shot::Chain {
                rig_entry(shell.pos, next, ship.pos, ship.heading, &world.tuning).map(|t| (t, Part::Rigging))
            } else {
                None
            };
            let first = match (hull, rig) {
                (Some(h), Some(r)) => Some(if r.0 < h.0 { r } else { h }),
                (h, r) => h.or(r),
            };
            if let Some((t, part)) = first
                && best.is_none_or(|(bt, _, _)| t < bt)
            {
                best = Some((t, k, part));
            }
        }
        let water = if next.z <= 0.0 { Some(shell.pos.z / (shell.pos.z - next.z).max(1e-9)) } else { None };
        let lerp = |t: f32| shell.pos.plus(V3::new(next.x - shell.pos.x, next.y - shell.pos.y, next.z - shell.pos.z).scale(t));
        match (best, water) {
            (Some((t, k, part)), w) if w.is_none_or(|w| t <= w) => {
                let at = lerp(t);
                hit(world, k, shell, part, at, tick, events);
                false
            }
            (_, Some(w)) => {
                let at = lerp(w);
                let at = V3::new(at.x, at.y, 0.0);
                let range = at.flat().distance(shell.from.flat());
                let id = world.ids.next_id();
                let kind = if shell.shot == Shot::Grape { EffectKind::Spatter } else { EffectKind::Splash };
                world.effects.push(Effect { id, kind, pos: at, ship: shell.from_ship, start: tick });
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

/// The part of a ship a shell meets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Hull,
    Rigging,
}

/// The most shot holes a ship keeps to draw.
pub const SCARS: usize = 24;

/// A shot hole in a ship's side, in her own frame, for the deck view.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scar {
    /// Metres forward of her middle, and the side: −1 port, +1 starboard.
    pub along: f32,
    pub side: f32,
}

/// A shell strikes ship `k` at `at`. Round and chain hole her hull, and may
/// spring a leak or dismount a gun (`damage`); chain in her rigging cuts a
/// mast's; grape costs her a gun crew for every few balls it puts into her.
fn hit(world: &mut World, k: usize, shell: &Shell, part: Part, at: V3, tick: u64, events: &mut Vec<Event>) {
    let tuning = &world.tuning;
    let mut holed = None;
    let strike = tuning.ship.hits_to_strike;
    let ship = &mut world.ships[k];
    let local = space::to_local(at.flat(), ship.pos, ship.heading);
    let ship_id = ship.id;
    let kind = match (part, shell.shot) {
        (Part::Rigging, _) => {
            ship.rigging += 1;
            events.push(Event::Rigging { shell: shell.id, ship: ship_id, along: local.x, up: at.z });
            crate::damage::rigging_hit(ship, local.x, tuning, events);
            EffectKind::Rigging
        }
        (Part::Hull, Shot::Grape) => {
            events.push(Event::Hit { shell: shell.id, ship: ship_id, along: local.x, up: at.z, shot: Shot::Grape });
            ship.grape += 1;
            if ship.grape >= tuning.ship.grape_per_crew.max(1) && ship.crews > 0 {
                ship.grape = 0;
                let gun = crate::gun_crews::lose_crew(ship, local, at.z, tuning);
                events.push(Event::CrewLost { ship: ship_id, gun });
            }
            EffectKind::Grape
        }
        (Part::Hull, shot) => {
            ship.hits += 1;
            events.push(Event::Hit { shell: shell.id, ship: ship_id, along: local.x, up: at.z, shot });
            if ship.scars.len() < SCARS {
                let side = if local.y < 0.0 { -1.0 } else { 1.0 };
                ship.scars.push(Scar { along: local.x, side });
            }
            if !ship.struck && ship.hits >= strike {
                ship.struck = true;
                events.push(Event::Struck { ship: ship_id });
            }
            holed = Some(local);
            EffectKind::Hit
        }
    };
    let id = world.ids.next_id();
    world.effects.push(Effect { id, kind, pos: at, ship: ship_id, start: tick });
    if let Some(local) = holed {
        crate::damage::hull_hit(world, k, local, at.z, events);
    }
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
    /// A grape ball in the sea: a small splash.
    Spatter,
    /// Grape into a ship: a burst of splinters, no smoke.
    Grape,
    /// Chain in a ship's rigging: torn canvas and spars.
    Rigging,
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
            EffectKind::Spatter => 24,
            EffectKind::Grape => 12,
            EffectKind::Rigging => 40,
        }
    }

    pub fn age(&self, now: u64) -> u64 {
        now.saturating_sub(self.start)
    }

    pub fn finished(&self, now: u64) -> bool {
        self.age(now) >= self.life()
    }
}
