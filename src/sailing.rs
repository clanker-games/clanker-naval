//! Ships and how they sail: heading, speed and the wind. Every ship, the crew's
//! and the computer's, sails by `sail` with the same tuning; only who sets her
//! rudder and sails differs.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::angle::{self, PI, TAU};
use crate::damage::{self, Leak, MASTS, Mast};
use crate::gun_crews::Order;
use crate::gunnery::{Board, Gun, Scar, Shot};
use crate::tuning::Tuning;

/// Whose a ship is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// The crew's.
    Ours,
    /// The computer's.
    Theirs,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ship {
    pub id: u32,
    pub side: Side,
    /// Her middle on the sea, metres.
    pub pos: Vec2,
    /// World angle of her bow, −π..π.
    pub heading: f32,
    /// Speed through the water, m/s.
    pub speed: f32,
    /// −1 hard to port .. 1 hard to starboard.
    pub rudder: f32,
    /// 0 furled, 1 battle sails, 2 full sail.
    pub sail: u8,
    /// Metres run since frame 0: the sea's texture scrolls by it.
    pub log: f32,
    /// Steps into her roll, so that ships do not roll together.
    pub roll_phase: u32,
    /// Hull hits taken, and whether she has struck.
    pub hits: u32,
    pub struck: bool,
    /// Chain shot into her rigging, all told. What it cut is in `masts`.
    pub rigging: u32,
    /// Grape balls taken since she last lost a gun crew.
    pub grape: u32,
    /// Her gun crews left, at guns or not.
    pub crews: u32,
    /// The side her crews fight: they cross to it.
    pub engaged: Board,
    /// Shot holes in her side, for the deck view.
    pub scars: Vec<Scar>,
    /// Shot holes at her waterline letting the sea in, and the water in her
    /// on each side, port then starboard, as a share of what founders her.
    pub leaks: Vec<Leak>,
    pub water: [f32; 2],
    /// Her masts, fore, main, mizzen: their rigging cut, or gone.
    pub masts: [Mast; MASTS],
    /// Her repair parties.
    pub parties: u32,
    /// Her twelve guns, by `gunnery::gun_index`.
    pub guns: Vec<Gun>,
    /// The captain's order to her gun crews, and the shot he has them load.
    pub order: Order,
    pub shot: Shot,
}

impl Ship {
    /// Her velocity over the sea.
    pub fn velocity(&self) -> Vec2 {
        Vec2::from_angle(self.heading) * self.speed
    }

    /// The share of her sail power her rigging still gives.
    pub fn sail_power(&self, tuning: &Tuning) -> f32 {
        damage::sail_power(self, tuning)
    }

    /// Her heel, radians, + to starboard (her starboard side down): the roll
    /// of the swell about her list.
    pub fn roll(&self, tick: u64, tuning: &Tuning) -> f32 {
        let period = (tuning.ship.roll_period * 60.0).round().max(1.0) as u64;
        let step = (tick + u64::from(self.roll_phase)) % period;
        let phase = step as f32 / period as f32 * TAU;
        angle::rad(tuning.ship.roll_deg) * trig::sin(phase) + damage::list(self, tuning)
    }
}

/// The share of top speed the wind gives a ship `off` radians off it, 0 head
/// to wind, π dead before it: the polar, read between its points.
pub fn polar(off: f32, tuning: &Tuning) -> f32 {
    let d = angle::deg(off.abs().min(PI));
    let table = &tuning.ship.polar;
    for pair in table.windows(2) {
        let ([a, sa], [b, sb]) = (pair[0], pair[1]);
        if d <= b {
            let t = if b > a { (d - a) / (b - a) } else { 1.0 };
            return sa + (sb - sa) * t.clamp(0.0, 1.0);
        }
    }
    table.last().map_or(0.0, |p| p[1])
}

/// The world angle the wind blows from.
pub fn wind_from(tuning: &Tuning) -> f32 {
    angle::from_compass(tuning.sea.wind_from)
}

/// How far `heading` is off the wind, 0 head to wind .. π dead before it.
pub fn off_wind(heading: f32, tuning: &Tuning) -> f32 {
    angle::wrap(heading - wind_from(tuning)).abs()
}

/// The speed the wind would give her at her heading and sails.
pub fn target_speed(ship: &Ship, tuning: &Tuning) -> f32 {
    let t = &tuning.ship;
    let sail = t.sail_factor[usize::from(ship.sail.min(2))];
    let wind = (tuning.sea.wind_speed / tuning.sea.wind_ref.max(0.1)).clamp(0.0, 1.5);
    t.top_speed
        * polar(off_wind(ship.heading, tuning), tuning)
        * sail
        * wind
        * ship.sail_power(tuning)
        * damage::water_speed(ship, tuning)
}

/// One step of sailing: speed eases toward what the wind gives, the rudder
/// turns her, faster with way on, and she moves.
pub fn sail(ship: &mut Ship, tuning: &Tuning) {
    let t = &tuning.ship;
    let target = if ship.struck { 0.0 } else { target_speed(ship, tuning) };
    ship.speed += (target - ship.speed) * (DT / t.accel_time.max(DT));
    let way = (ship.speed / t.top_speed.max(0.1)).clamp(0.0, 1.0);
    let rate = angle::rad(t.turn_rate) * (t.turn_at_rest + (1.0 - t.turn_at_rest) * way);
    ship.heading = angle::wrap(ship.heading + ship.rudder.clamp(-1.0, 1.0) * rate * DT);
    let step = ship.speed * DT;
    ship.pos += Vec2::from_angle(ship.heading) * step;
    ship.log += step;
    if ship.log > 1.0e5 {
        ship.log -= 1.0e5;
    }
}

/// The computer's captains: each closes on the crew's ship when far, opens
/// when near, and between brings her abeam on whichever side needs the least
/// turn, so her guns bear; and keeps out of irons.
pub fn ai_helms(ships: &mut [Ship], tuning: &Tuning) {
    let Some(ours) = ships.iter().find(|s| s.side == Side::Ours).map(|s| s.pos) else {
        return;
    };
    for ship in ships.iter_mut().filter(|s| s.side == Side::Theirs) {
        if ship.struck {
            ship.rudder = 0.0;
            ship.sail = 0;
            continue;
        }
        let e = &tuning.enemy;
        let to_us = ours - ship.pos;
        let dist = to_us.length();
        let mut want = if dist > e.far {
            to_us.angle()
        } else if dist < e.near {
            angle::wrap(to_us.angle() + PI)
        } else {
            // Abeam: her course square to the line between them, the nearer of
            // the two, edged toward us when beyond her fighting range and away
            // inside it.
            let a = angle::wrap(to_us.angle() + PI / 2.0);
            let b = angle::wrap(to_us.angle() - PI / 2.0);
            let (abeam, sign) =
                if angle::wrap(a - ship.heading).abs() <= angle::wrap(b - ship.heading).abs() { (a, 1.0) } else { (b, -1.0) };
            let edge = ((dist - e.range) / e.range.max(1.0) * 2.0).clamp(-1.0, 1.0) * angle::rad(30.0);
            angle::wrap(abeam - sign * edge)
        };
        // Never head into the wind closer than its edge.
        let from = wind_from(tuning);
        let off = angle::wrap(want - from);
        let edge = angle::rad(50.0);
        if off.abs() < edge {
            want = angle::wrap(from + if off >= 0.0 { edge } else { -edge });
        }
        ship.rudder = (angle::wrap(want - ship.heading) / 0.25).clamp(-1.0, 1.0);
        ship.sail = e.sail;
    }
}
