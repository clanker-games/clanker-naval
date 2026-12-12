//! The gun view: the gun's captain looks out along her beam. Across the screen
//! is relative bearing, the beam in the middle, so a port gun has the bow on the
//! right and a starboard gun has it on the left. Down the screen is the angle
//! below the horizon. How far off a ship is reads from her size, a step of the
//! range ladder, and from the splashes; there is no range number.
//!
//! The view is wider than the gun's arc on purpose: a ship outside the arc is
//! seen, and the gun cannot be trained on her.

use engine::prelude::*;

use crate::angle::{self, PI};
use crate::crew::Deck;
use crate::damage::{MASTS, Mast};
use crate::gunnery::{self, Board, EffectKind};
use crate::hud::{self, BRASS, FOAM, NAVY, RED, SAIL, SEA, SMOKE, WOOD, YELLOW};
use crate::gunnery::Shot;
use crate::sailing::Side;
use crate::space;
use crate::tuning::Tuning;
use crate::{SCREEN_H, SCREEN_W, World};

/// The range ladder: the enemy's hull length in pixels at each step, near to far.
pub const LADDER: [f32; 13] = [320.0, 240.0, 180.0, 136.0, 104.0, 80.0, 60.0, 44.0, 32.0, 22.0, 14.0, 8.0, 4.0];
/// Her hull at each step, with the bowsprit and her ensign.
pub const LADDER_SPRITES: [&str; 13] = [
    "enemy_r00", "enemy_r01", "enemy_r02", "enemy_r03", "enemy_r04", "enemy_r05", "enemy_r06",
    "enemy_r07", "enemy_r08", "enemy_r09", "enemy_r10", "enemy_r11", "enemy_r12",
];
/// Each mast at each step, with its yards, sails and rigging, drawn on her hull
/// at its origin while the mast stands: fore, main, mizzen, as `damage::MASTS`.
pub const LADDER_MASTS: [[&str; MASTS]; 13] = [
    ["enemy_r00_fore", "enemy_r00_main", "enemy_r00_mizzen"],
    ["enemy_r01_fore", "enemy_r01_main", "enemy_r01_mizzen"],
    ["enemy_r02_fore", "enemy_r02_main", "enemy_r02_mizzen"],
    ["enemy_r03_fore", "enemy_r03_main", "enemy_r03_mizzen"],
    ["enemy_r04_fore", "enemy_r04_main", "enemy_r04_mizzen"],
    ["enemy_r05_fore", "enemy_r05_main", "enemy_r05_mizzen"],
    ["enemy_r06_fore", "enemy_r06_main", "enemy_r06_mizzen"],
    ["enemy_r07_fore", "enemy_r07_main", "enemy_r07_mizzen"],
    ["enemy_r08_fore", "enemy_r08_main", "enemy_r08_mizzen"],
    ["enemy_r09_fore", "enemy_r09_main", "enemy_r09_mizzen"],
    ["enemy_r10_fore", "enemy_r10_main", "enemy_r10_mizzen"],
    ["enemy_r11_fore", "enemy_r11_main", "enemy_r11_mizzen"],
    ["enemy_r12_fore", "enemy_r12_main", "enemy_r12_mizzen"],
];
/// The order her masts are drawn in, so the main's stays lie over the others.
const MAST_ORDER: [usize; MASTS] = [0, 2, 1];
/// Where each mast steps on the drawings, in hull lengths forward of the
/// origin (under the mainmast) and up from the waterline to her deck.
const MAST_ALONG: [f32; MASTS] = [0.30, 0.02, -0.30];
const MAST_DECK: [f32; MASTS] = [0.150, 0.150, 0.171];

/// How a gun's view maps the world to the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    /// The beam's relative bearing, the screen's middle.
    pub center: f32,
    /// Pixels a radian, across and down.
    pub kx: f32,
    pub ky: f32,
    /// The horizon's row, moved by the roll.
    pub horizon: f32,
    /// Half the view's width, radians.
    pub half_width: f32,
    /// The eye: where on the sea, how high, and the ship's heading.
    pub eye: Vec2,
    pub eye_height: f32,
    pub heading: f32,
}

impl Lens {
    /// The lens of gun `i` of a ship at `pos` heading `heading`, rolled `roll`.
    pub fn new(i: u32, pos: Vec2, heading: f32, roll: f32, tuning: &Tuning) -> Lens {
        let v = &tuning.view;
        let m = gunnery::mount(i);
        let width = angle::rad(v.width_deg);
        let kx = SCREEN_W / width;
        let ky = kx * v.vertical_scale;
        let (base, eye_height) = match m.deck {
            Deck::Upper => (v.horizon_upper, v.eye_upper),
            Deck::Lower => (v.horizon_lower, v.eye_lower),
        };
        let (local, _) = gunnery::muzzle_local(i, tuning);
        Lens {
            center: m.board.beam(),
            kx,
            ky,
            horizon: base + gunnery::roll_on(i, roll) * ky,
            half_width: width / 2.0,
            eye: space::to_world(local, pos, heading),
            eye_height,
            heading,
        }
    }

    /// The lens of the crew's gun `i` now.
    pub fn of(world: &World, i: u32) -> Lens {
        let ship = world.own_ship();
        Lens::new(i, ship.pos, ship.heading, ship.roll(world.tick, &world.tuning), &world.tuning)
    }

    /// How far a relative bearing is from the view's middle, −π..π.
    pub fn offset(&self, rel_bearing: f32) -> f32 {
        angle::wrap(rel_bearing - self.center)
    }

    /// The column of a relative bearing.
    pub fn x_of(&self, rel_bearing: f32) -> f32 {
        SCREEN_W / 2.0 + self.offset(rel_bearing) * self.kx
    }

    /// Whether a relative bearing is inside the view's width.
    pub fn sees(&self, rel_bearing: f32) -> bool {
        self.offset(rel_bearing).abs() <= self.half_width
    }

    /// The relative bearing of a point on the sea from the eye.
    pub fn bearing_of(&self, p: Vec2) -> f32 {
        angle::wrap((p - self.eye).angle() - self.heading)
    }

    /// The row of a point `z` metres up, `dist` metres off.
    pub fn y_of(&self, dist: f32, z: f32) -> f32 {
        self.horizon + trig::atan2(self.eye_height - z, dist.max(0.01)) * self.ky
    }

    /// Where a point of the world falls on the screen, and how far off it is,
    /// if it is inside the view's width.
    pub fn project(&self, p: space::V3) -> Option<(Vec2, f32)> {
        let flat = p.flat();
        let dist = flat.distance(self.eye);
        let rel = self.bearing_of(flat);
        self.sees(rel).then(|| (vec2(self.x_of(rel), self.y_of(dist, p.z)), dist))
    }

    /// The row the gun's bore points at, far off: its elevation with the roll.
    pub fn bore_y(&self, elevation_with_roll: f32) -> f32 {
        // The screen rolls with the ship, so this row is the gun's own elevation
        // off the unrolled horizon: the bore stays put as the sea tilts.
        self.horizon - elevation_with_roll * self.ky
    }
}

/// The range ladder's step for a ship `dist` metres off: the step whose hull
/// length is nearest, by ratio, to her length as it would look.
pub fn ladder_step(dist: f32, tuning: &Tuning) -> usize {
    let kx = SCREEN_W / angle::rad(tuning.view.width_deg);
    let px = tuning.ship.hull_length / dist.max(1.0) * kx * tuning.view.ladder_scale;
    let mut best = (f32::MAX, 0);
    for (i, w) in LADDER.iter().enumerate() {
        let ratio = if px > *w { px / w } else { w / px };
        if ratio < best.0 {
            best = (ratio, i);
        }
    }
    best.1
}

/// Whether a ship should be drawn facing right on the screen: her bow toward
/// the right of a view looking along `view_dir`.
pub fn faces_right(her_heading: f32, view_dir: f32) -> bool {
    trig::cos(her_heading - (view_dir + PI / 2.0)) >= 0.0
}

/// Things far to near, so the near ones cover the far.
enum Thing {
    Ship(usize),
    Effect(usize),
    Shell(usize),
}

pub fn draw(world: &World, _seat: u32, i: u32, d: &mut DrawList) {
    let lens = Lens::of(world, i);
    let m = gunnery::mount(i);
    let tick = world.tick;
    let own = world.own_ship();
    let h = lens.horizon;

    d.clear(SEA[2]);
    d.gradient(Rect::new(0.0, 0.0, SCREEN_W, h.max(1.0)), &[NAVY[1], SEA[5], SEA[6], SAIL[2]]).tag("sky", 0);
    d.gradient(Rect::new(0.0, h, SCREEN_W, SCREEN_H - h), &[SEA[5], SEA[4], SEA[3], SEA[2], SEA[1]]).tag("sea", 0);
    d.noise(Rect::new(0.0, h + 6.0, SCREEN_W, SCREEN_H - h), &[SEA[3], SEA[2]], 10, 7).octaves(2).tag("sea", 1);
    let drift = (tick / 4 % 64) as f32;
    for k in 0..12 {
        d.sprite("swell_far", vec2(k as f32 * 64.0 - drift, h)).frame(((tick / 24) % 4) as u32).tag("sea", 2);
    }

    // Far to near.
    let mut things: Vec<(f32, u32, Thing)> = Vec::new();
    for (k, ship) in world.ships.iter().enumerate() {
        if ship.id != own.id {
            things.push((ship.pos.distance(lens.eye), ship.id, Thing::Ship(k)));
        }
    }
    for (k, e) in world.effects.iter().enumerate() {
        // Our own flash and the blows on our own ship are drawn up close, below.
        if e.ship == own.id && matches!(e.kind, EffectKind::Muzzle | EffectKind::Hit | EffectKind::Grape | EffectKind::Rigging) {
            continue;
        }
        things.push((e.pos.flat().distance(lens.eye), e.id, Thing::Effect(k)));
    }
    for (k, s) in world.shells.iter().enumerate() {
        things.push((s.pos.flat().distance(lens.eye), s.id, Thing::Shell(k)));
    }
    things.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    for (dist, _, thing) in &things {
        match thing {
            Thing::Ship(k) => draw_ship(world, &lens, *k, *dist, d),
            Thing::Effect(k) => draw_effect(world, &lens, *k, d),
            Thing::Shell(k) => {
                let shell = &world.shells[*k];
                if *dist > 6.0
                    && let Some((p, dist)) = lens.project(shell.pos)
                {
                    let (name, frame) = match shell.shot {
                        Shot::Chain if dist < 220.0 => ("shot_chain", ((tick + u64::from(shell.id)) / 4 % 4) as u32),
                        Shot::Round if dist < 160.0 => ("shot_round", 0),
                        _ => ("shot_round_far", 0),
                    };
                    d.sprite(name, p).frame(frame).tag("shell", shell.id);
                }
            }
        }
    }

    // Near swell, then our own side.
    let near_y = match m.deck {
        Deck::Upper => 300.0,
        Deck::Lower => 304.0,
    };
    for k in 0..12 {
        d.sprite("swell_near", vec2(k as f32 * 64.0 - (tick / 2 % 64) as f32, near_y)).frame(((tick / 15) % 4) as u32).tag("sea", 3);
    }
    match m.deck {
        Deck::Lower => gun_port(d),
        Deck::Upper => bulwark(d, m.board),
    }
    draw_gun(world, &lens, i, d);
    draw_arc(world, &lens, i, d);
    blows_on_us(world, &lens, d);
    gun_hud(world, i, d);
}

/// Shot striking our own ship, seen from the gun: splinters over the side
/// where it struck if that is in view, and torn canvas overhead for chain.
fn blows_on_us(world: &World, lens: &Lens, d: &mut DrawList) {
    let own = world.own_ship();
    for e in world.effects.iter().filter(|e| e.ship == own.id) {
        let age = e.age(world.tick);
        let rel = lens.bearing_of(e.pos.flat());
        if !lens.sees(rel) {
            continue;
        }
        let x = lens.x_of(rel).round();
        match e.kind {
            EffectKind::Hit if age < 9 => {
                d.sprite("burst_near", vec2(x, 314.0)).frame((age / 3) as u32).tag("hit", e.id);
            }
            EffectKind::Hit if age < 48 => {
                d.sprite("smoke_mid", vec2(x, 300.0 - age as f32 * 0.3)).frame((age / 10).min(4) as u32).tag("hit", e.id);
            }
            EffectKind::Grape if age < 9 => {
                d.sprite("burst_mid", vec2(x, 318.0)).frame((age / 3) as u32).tag("hit", e.id);
            }
            EffectKind::Rigging if age < 12 => {
                d.sprite("burst_mid", vec2(x, 24.0 + age as f32 * 2.0)).frame((age / 4).min(2) as u32).tag("hit", e.id);
            }
            _ => {}
        }
    }
}

/// An enemy ship at her step of the range ladder.
fn draw_ship(world: &World, lens: &Lens, k: usize, dist: f32, d: &mut DrawList) {
    let ship = &world.ships[k];
    let rel = lens.bearing_of(ship.pos);
    // Draw her while any of her could show: half her length past the edge.
    let margin = world.tuning.ship.hull_length / dist.max(1.0);
    if lens.offset(rel).abs() > lens.half_width + margin {
        return;
    }
    let step = ladder_step(dist, &world.tuning);
    let x = lens.x_of(rel);
    let y = lens.y_of(dist, 0.0);
    let view_dir = lens.heading + lens.center;
    let right = faces_right(ship.heading, view_dir);
    let (tag, mast_tag) = if ship.side == Side::Theirs { ("enemy", "enemy_mast") } else { ("ship", "ship_mast") };
    let at = vec2(x, y);
    d.sprite(LADDER_SPRITES[step], at).flip_x(!right).tag(tag, ship.id);
    // Her masts as they stand; one gone by the board leaves its stump and the
    // wreck alongside, or the jury mast her people set up in its place.
    for m in MAST_ORDER {
        let mast = &ship.masts[m];
        if !mast.down {
            d.sprite(LADDER_MASTS[step][m], at).flip_x(!right).tag(mast_tag, m as u32);
        } else if step + 1 < LADDER.len() {
            // Hull-down, the last step shows nothing below her topsails.
            draw_lost_mast(mast, m, at, LADDER[step], right, d);
        }
    }
}

/// A mast she has lost, at a hull `len` pixels long whose origin is at `at`:
/// the stump, with the mast and a sail over the side; or a jury mast.
fn draw_lost_mast(mast: &Mast, m: usize, at: Vec2, len: f32, right: bool, d: &mut DrawList) {
    let fwd = if right { 1.0 } else { -1.0 };
    let foot = vec2((at.x + fwd * MAST_ALONG[m] * len).round(), (at.y - MAST_DECK[m] * len).round());
    let wide = (0.011 * len).round().max(1.0);
    if mast.jury {
        // A spare spar stepped where the mast stood, a third its height, with
        // one small sail.
        let top = (0.34 * len).round().max(2.0);
        let sail = vec2((0.09 * len).round().max(2.0), (0.10 * len).round().max(2.0));
        let corner = vec2(foot.x - (sail.x / 2.0).floor(), (foot.y - top * 0.8).round());
        // Its edges in shadow so it reads against a pale sky, and its yard.
        d.rect(Rect::new(corner.x, corner.y, sail.x, sail.y), SAIL[0]).tag("jury", m as u32);
        if sail.x >= 4.0 && sail.y >= 4.0 {
            d.rect(Rect::new(corner.x + 1.0, corner.y + 1.0, sail.x - 2.0, sail.y - 2.0), SAIL[1]).tag("jury", m as u32);
            d.rect(Rect::new(corner.x - 1.0, corner.y - 1.0, sail.x + 2.0, 1.0), WOOD[1]).tag("jury", m as u32);
        }
        d.rect(Rect::new(foot.x, foot.y - top, wide, top), WOOD[1]).tag("jury", m as u32);
        return;
    }
    // The stump above her rail.
    let stump = (0.05 * len).round().max(1.0);
    d.rect(Rect::new(foot.x, foot.y - stump, wide, stump), WOOD[1]).tag("fallen", m as u32);
    // The mast over the side, trailing aft from its foot into the sea, and its
    // canvas awash at her waterline.
    if len >= 14.0 {
        let over = vec2((foot.x - fwd * 0.16 * len).round(), at.y.round() + 1.0);
        d.line(foot, over, WOOD[2]).tag("fallen", m as u32);
        let sail = vec2((0.12 * len).round().max(2.0), (0.025 * len).round().max(1.0));
        let left = if right { over.x - sail.x } else { over.x };
        d.rect(Rect::new(left, at.y.round() - sail.y + 1.0, sail.x, sail.y), SAIL[0]).tag("fallen", m as u32);
    }
}

/// A splash, a hit or another ship's muzzle, sized by how far off it is.
fn draw_effect(world: &World, lens: &Lens, k: usize, d: &mut DrawList) {
    let e = &world.effects[k];
    let Some((p, dist)) = lens.project(e.pos) else {
        return;
    };
    let age = e.age(world.tick);
    match e.kind {
        EffectKind::Splash => {
            let frame = (age / 6).min(5) as u32;
            let name = if dist < 150.0 {
                "splash_near"
            } else if dist < 700.0 {
                "splash_mid"
            } else {
                "splash_far"
            };
            d.sprite(name, p).frame(frame).tag("splash", e.id);
        }
        EffectKind::Hit => {
            if age < 9 {
                let name = if dist < 250.0 { "burst_near" } else { "burst_mid" };
                d.sprite(name, p).frame((age / 3) as u32).tag("hit", e.id);
            }
            let name = if dist < 250.0 {
                "smoke_mid"
            } else {
                "smoke_far"
            };
            let rise = age as f32 * 0.15;
            d.sprite(name, p - vec2(0.0, rise)).frame((age / 10).min(4) as u32).tag("hit", e.id);
        }
        EffectKind::Muzzle => {
            if age < 9 {
                let name = if dist < 300.0 { "flash_mid" } else { "flash_far" };
                d.sprite(name, p).frame((age / 3) as u32).tag("flash", e.id);
            }
            // Her gunsmoke hangs along her side.
            let name = if dist < 300.0 { "smoke_mid" } else { "smoke_far" };
            d.sprite(name, p - vec2(0.0, age as f32 * 0.1)).frame((age / 12).min(4) as u32).tag("smoke", e.id);
        }
        EffectKind::Spatter => {
            let name = if dist < 150.0 { "splash_mid" } else { "splash_far" };
            d.sprite(name, p).frame((age / 4).min(5) as u32).tag("splash", e.id);
        }
        EffectKind::Grape => {
            if age < 9 && dist < 400.0 {
                d.sprite("burst_mid", p).frame((age / 3) as u32).tag("hit", e.id);
            } else if age < 6 {
                d.sprite("flash_far", p).frame((age / 2) as u32).tag("hit", e.id);
            }
        }
        EffectKind::Rigging => {
            // Torn canvas and splinters among her sails.
            let name = if dist < 250.0 { "burst_mid" } else { "flash_far" };
            if age < 9 {
                d.sprite(name, p).frame((age / 3) as u32).tag("hit", e.id);
            }
            let name = if dist < 250.0 { "smoke_mid" } else { "smoke_far" };
            d.sprite(name, p + vec2(0.0, age as f32 * 0.25)).frame((age / 8).min(4) as u32).tag("hit", e.id);
        }
    }
}

/// Where the gun's trunnions sit on the screen, and whether she is drawn
/// pointing left.
fn gun_pivot(i: u32) -> (Vec2, bool) {
    let m = gunnery::mount(i);
    let y = match m.deck {
        Deck::Upper => 326.0,
        Deck::Lower => 312.0,
    };
    match m.board {
        Board::Port => (vec2(118.0, y), false),
        Board::Starboard => (vec2(SCREEN_W - 118.0, y), true),
    }
}

/// The gun itself, raised to her elevation, and her flash and smoke.
fn draw_gun(world: &World, _lens: &Lens, i: u32, d: &mut DrawList) {
    let gun = &world.own_ship().guns[i as usize];
    let (pivot, left) = gun_pivot(i);
    let turn = if left { gun.elevation } else { -gun.elevation };
    d.sprite("gun_barrel", pivot).flip_x(left).rotate(turn).tag("gun", i);
    d.sprite("gun_carriage", pivot).flip_x(left).tag("gun", i);
    if let Some(at) = gun.fired_at {
        let age = world.tick.saturating_sub(at);
        let dir = if left { Vec2::from_angle(PI + gun.elevation) } else { Vec2::from_angle(-gun.elevation) };
        let tip = pivot + dir * 92.0;
        if age < 9 {
            d.sprite("flash_near", tip).flip_x(left).rotate(turn).frame((age / 3) as u32).tag("flash", i);
        }
        if age < 60 {
            let drift = vec2(if left { -1.0 } else { 1.0 } * age as f32 * 0.8, -(age as f32) * 0.3);
            d.sprite("smoke_near", tip + dir * 20.0 + drift).frame((age / 12).min(4) as u32).tag("smoke", i);
        }
    }
}

/// The arc the gun can train through, bracketed under the horizon, and the
/// mark where her bore points.
fn draw_arc(world: &World, lens: &Lens, i: u32, d: &mut DrawList) {
    let ship = world.own_ship();
    let gun = &ship.guns[i as usize];
    let arc = angle::rad(world.tuning.gunnery.arc_deg);
    let beam = lens.center;
    let (x0, x1) = (lens.x_of(beam - arc), lens.x_of(beam + arc));
    let y = (lens.horizon + 14.0).round();
    let (l, r) = (x0.min(x1).round(), x0.max(x1).round());
    d.rect(Rect::new(l, y, r - l + 1.0, 1.0), BRASS[0]).tag("arc", i);
    d.rect(Rect::new(l, y - 4.0, 1.0, 5.0), BRASS[1]).tag("arc", i);
    d.rect(Rect::new(r, y - 4.0, 1.0, 5.0), BRASS[1]).tag("arc", i);
    // The bore: where she points, with her roll.
    let x = lens.x_of(gunnery::bearing(i, gun)).round();
    let roll = ship.roll(world.tick, &world.tuning);
    let by = lens.bore_y(gun.elevation + gunnery::roll_on(i, roll)).round();
    d.rect(Rect::new(x, y - 2.0, 1.0, 3.0), YELLOW).tag("aim", i);
    d.rect(Rect::new(x - 4.0, by, 3.0, 1.0), YELLOW).tag("aim", i);
    d.rect(Rect::new(x + 2.0, by, 3.0, 1.0), YELLOW).tag("aim", i);
    d.rect(Rect::new(x, by - 4.0, 1.0, 3.0), YELLOW).tag("aim", i);
}

/// The port the lower battery looks out of: the deck's dark timbers round it.
fn gun_port(d: &mut DrawList) {
    d.rect(Rect::new(0.0, 0.0, 28.0, SCREEN_H), WOOD[0]).tag("frame", 0);
    d.rect(Rect::new(SCREEN_W - 28.0, 0.0, 28.0, SCREEN_H), WOOD[0]).tag("frame", 0);
    d.rect(Rect::new(0.0, 0.0, SCREEN_W, 18.0), WOOD[0]).tag("frame", 0);
    d.rect(Rect::new(26.0, 18.0, 2.0, 300.0), WOOD[2]).tag("frame", 0);
    d.rect(Rect::new(28.0, 16.0, SCREEN_W - 56.0, 2.0), WOOD[1]).tag("frame", 0);
    d.rect(Rect::new(0.0, 318.0, SCREEN_W, 42.0), WOOD[1]).tag("frame", 0);
    d.rect(Rect::new(0.0, 318.0, SCREEN_W, 2.0), WOOD[3]).tag("frame", 0);
    for k in 0..8 {
        d.rect(Rect::new(0.0, 326.0 + k as f32 * 5.0, SCREEN_W, 1.0), WOOD[0]).tag("frame", 0);
    }
}

/// The weather deck's bulwark and the shrouds that rise from it.
fn bulwark(d: &mut DrawList, board: Board) {
    // Shrouds: the lower rigging, in two groups, slanting in toward their masts.
    for (base, lean) in [(70.0f32, -70.0f32), (470.0, 60.0)] {
        for k in 0..4 {
            let x = base + k as f32 * 22.0;
            let lean = if board == Board::Starboard { -lean } else { lean };
            d.line(vec2(x, 322.0), vec2(x + lean, 0.0), SMOKE[0]).tag("rigging", k);
        }
        for r in 0..14 {
            let y = 300.0 - r as f32 * 22.0;
            let t = (322.0 - y) / 322.0;
            let lean = if board == Board::Starboard { -lean } else { lean };
            let x0 = base + lean * t;
            d.line(vec2(x0, y), vec2(x0 + 66.0, y), SMOKE[1]).tag("rigging", 10 + r);
        }
    }
    d.rect(Rect::new(0.0, 322.0, SCREEN_W, 38.0), WOOD[2]).tag("frame", 0);
    d.rect(Rect::new(0.0, 318.0, SCREEN_W, 5.0), WOOD[3]).tag("frame", 0);
    d.rect(Rect::new(0.0, 323.0, SCREEN_W, 1.0), WOOD[1]).tag("frame", 0);
    for k in 0..5 {
        d.rect(Rect::new(0.0, 330.0 + k as f32 * 6.0, SCREEN_W, 1.0), WOOD[1]).tag("frame", 0);
    }
}

fn gun_hud(world: &World, i: u32, d: &mut DrawList) {
    let ship = world.own_ship();
    let gun = &ship.guns[i as usize];
    let m = gunnery::mount(i);
    let deck = match m.deck {
        Deck::Upper => "UPPER",
        Deck::Lower => "LOWER",
    };
    let board = match m.board {
        Board::Port => "PORT",
        Board::Starboard => "STARBOARD",
    };
    let slot = ["AFT", "WAIST", "FORE"][m.slot as usize];
    hud::panel(d, Rect::new(30.0, 22.0, 196.0, 44.0));
    hud::text(d, vec2(36.0, 26.0), format!("{deck} {board} {slot} GUN"), FOAM);
    let e = angle::deg(gun.elevation);
    let t = angle::deg(gun.train);
    let toward = if t.abs() < 0.5 {
        "ON THE BEAM".to_string()
    } else {
        // Right on the screen is toward the bow to port, the stern to starboard.
        let fwd = (t > 0.0) == (m.board == Board::Port);
        format!("{:.0} {}", t.abs(), if fwd { "FORWARD" } else { "AFT" })
    };
    hud::text(d, vec2(36.0, 38.0), format!("ELEV {e:+.1}  {toward}"), FOAM);
    let shot = gun.shot.name();
    if ship.struck || gun.reload == 0 {
        hud::text(d, vec2(36.0, 50.0), format!("{shot} LOADED"), YELLOW);
    } else {
        let total = (world.tuning.gunnery.reload * 60.0).max(1.0);
        let done = 1.0 - gun.reload as f32 / total;
        hud::text(d, vec2(36.0, 50.0), shot, SMOKE[3]);
        d.rect(Rect::new(100.0, 52.0, 100.0, 5.0), SMOKE[0]).tag("hud", 3);
        d.rect(Rect::new(100.0, 52.0, (100.0 * done).round(), 5.0), BRASS[1]).tag("hud", 3);
    }
    if crate::damage::awash(ship, i, &world.tuning) && !ship.struck {
        hud::text(d, vec2(36.0, 72.0), "PORT SHUT: SHE LISTS THIS WAY", RED[2]);
    }
    let strike = world.tuning.ship.hits_to_strike;
    if ship.hits > 0 && !ship.struck {
        hud::text(d, vec2(SCREEN_W - 140.0, 38.0), format!("OUR HULL {}/{strike}", ship.hits), RED[2]);
    }
    let water = crate::damage::water(ship);
    if (water > 0.005 || !ship.leaks.is_empty()) && !ship.struck {
        hud::text(d, vec2(SCREEN_W - 140.0, 50.0), format!("WATER {:.0}%", water * 100.0), RED[2]);
    }
    if let Some(enemy) = world.ships.iter().find(|s| s.side == Side::Theirs) {
        if ship.struck {
            hud::big(d, SCREEN_W / 2.0, 70.0, crate::deck_view::strike_banner(ship, true), RED[2]);
        } else if enemy.struck {
            hud::big(d, SCREEN_W / 2.0, 70.0, crate::deck_view::strike_banner(enemy, false), YELLOW);
        } else if enemy.hits > 0 {
            hud::text(d, vec2(SCREEN_W - 140.0, 26.0), format!("HITS {}/{}", enemy.hits, world.tuning.ship.hits_to_strike), FOAM);
        }
    }
    let order = ship.order;
    let color = if order == crate::Order::FireAsSheBears { YELLOW } else { SAIL[1] };
    hud::text(d, vec2(SCREEN_W - 8.0 - (6 + order.name().len()) as f32 * 8.0, SCREEN_H - 14.0), format!("GUNS: {}", order.name()), color);
    hud::text(d, vec2(36.0, SCREEN_H - 14.0), "ARROWS AIM  A FIRE  START SHOT  B STAND DOWN", SAIL[2]);
}
