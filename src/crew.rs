//! The crew on deck: walking, the ladder between decks, and the stations a
//! sailor works, the helm and the guns. A sailor's place is in her ship's own
//! frame, metres from her middle, +x toward the bow and +y to starboard.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::angle::{self, PI};
use crate::damage::{self, Job, PUMP};
use crate::gunnery::{self, Board, GUNS, SLOT_X};
use crate::sailing::Ship;
use crate::{Event, World};

/// Deck pixels a metre in the top-down view.
pub const PX_PER_M: f32 = 4.0;

/// The weather deck, open to the sky, with the upper battery and the helm; or
/// the gun deck under it, with the lower battery.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Deck {
    Upper,
    Lower,
}

/// What a sailor is working.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Station {
    Helm,
    Gun(u32),
    /// The chain pumps on the gun deck: any number of seats may man them.
    Pump,
    /// A job of repair: one seat a job.
    Mend(Job),
}

/// A seat's sailor aboard the crew's ship.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sailor {
    pub seat: u32,
    /// Whether she is on deck. A seat no one plays has her below: she comes up
    /// when her seat presses a button, and goes below when it is away.
    pub aboard: bool,
    pub deck: Deck,
    pub pos: Vec2,
    /// Which way she faces, in her ship's frame.
    pub facing: f32,
    /// Steps spent walking, for the walk's frames.
    pub stride: u32,
    pub station: Option<Station>,
}

/// The hull's half breadth at `x` metres from her middle, from the plan the deck
/// sprites are drawn to: 196 pixels stem to stern, 52 across.
pub fn hull_half_width(x: f32) -> f32 {
    let u = (x * PX_PER_M + 98.0) / 196.0;
    if !(0.0..=1.0).contains(&u) {
        return 0.0;
    }
    let half = if u < 0.70 {
        26.0 * (0.80 + 0.20 * trig::sin((u / 0.35).min(1.0) * PI / 2.0))
    } else {
        26.0 * trig::cos((u - 0.70) / 0.30 * PI / 2.0).max(0.0)
    };
    half / PX_PER_M
}

/// How far from the centreline a sailor may stand at `x`: inside the bulwarks.
pub fn walk_half_width(x: f32) -> f32 {
    (hull_half_width(x) - 1.2).max(0.0)
}

/// The deck's walkable length, metres from her middle.
pub const WALK_AFT: f32 = -23.0;
pub const WALK_FORE: f32 = 20.0;

/// Where the ladder between the decks is.
pub const LADDER: Vec2 = vec2(7.1, 2.4);
/// Where the helmsman stands, abaft the wheel.
pub const HELM: Vec2 = vec2(-20.0, 0.0);

/// Where seat `seat`'s sailor comes on deck: forward of the helm, a stride
/// apart, so two never stand on one spot.
pub fn muster_point(seat: u32) -> Vec2 {
    HELM + vec2(3.0 + seat as f32 * 1.5, 0.0)
}

/// Where a gun's crew stands to work her.
pub fn gun_stand(i: u32) -> Vec2 {
    let m = gunnery::mount(i);
    vec2(SLOT_X[m.slot as usize], m.board.sign() * 4.0)
}

/// What a sailor can reach from where she stands, the nearest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Helm,
    Ladder,
    Gun(u32),
    Pump,
    Mend(Job),
}

/// The nearest thing within reach of a sailor on `deck` of `ship` at `pos`,
/// leaving out the stations in `taken`, which other seats work. A dismounted
/// gun is a job, not a gun to man.
pub fn in_reach(ship: &Ship, deck: Deck, pos: Vec2, reach: f32, taken: &[Station]) -> Option<Reach> {
    let mut best: Option<(f32, Reach)> = None;
    let mut consider = |at: Vec2, what: Reach| {
        let d = pos.distance(at);
        if d <= reach && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, what));
        }
    };
    consider(LADDER, Reach::Ladder);
    if deck == Deck::Upper && !taken.contains(&Station::Helm) {
        consider(HELM, Reach::Helm);
    }
    for i in 0..GUNS {
        if gunnery::mount(i).deck != deck {
            continue;
        }
        if ship.guns[i as usize].dismounted {
            if !taken.contains(&Station::Mend(Job::Gun(i))) {
                consider(gun_stand(i), Reach::Mend(Job::Gun(i)));
            }
        } else if !taken.contains(&Station::Gun(i)) {
            consider(gun_stand(i), Reach::Gun(i));
        }
    }
    if deck == Deck::Lower {
        consider(PUMP, Reach::Pump);
    }
    for job in damage::jobs(ship) {
        if matches!(job, Job::Gun(_)) || taken.contains(&Station::Mend(job)) {
            continue;
        }
        if let Some((at_deck, at)) = damage::place(ship, job)
            && at_deck == deck
        {
            consider(at, Reach::Mend(job));
        }
    }
    best.map(|(_, what)| what)
}

/// The stations seats other than `seat` work now.
pub fn taken_by_others(world: &World, seat: u32) -> Vec<Station> {
    world.crew.iter().filter(|s| s.seat != seat && s.aboard).filter_map(|s| s.station).collect()
}

/// Whether an input holds any button: a seat's first press brings her on deck.
fn holds_any(input: &Input) -> bool {
    input.left || input.right || input.up || input.down || input.a || input.b || input.start
}

/// One step of a seat: come on deck, go below, walk, or work the station.
pub fn act(world: &mut World, seat: u32, input: &Input, prev: &Input, events: &mut Vec<Event>) {
    let s = seat as usize;
    if !world.crew[s].aboard {
        if !input.away && holds_any(input) {
            let sailor = &mut world.crew[s];
            sailor.aboard = true;
            sailor.deck = Deck::Upper;
            sailor.pos = muster_point(seat);
            sailor.facing = 0.0;
            sailor.stride = 0;
            events.push(Event::Mustered { seat });
        }
        return;
    }
    let pressed = input.newly_pressed(prev);
    let tuning = world.tuning.clone();
    if input.away {
        // Her player is gone: she leaves her station and goes below.
        if world.crew[s].station.is_some() {
            if world.crew[s].station == Some(Station::Helm) {
                world.ships[0].rudder = 0.0;
            }
            leave(world, seat, events);
        }
        world.crew[s].aboard = false;
        events.push(Event::WentBelow { seat });
        return;
    }
    match world.crew[s].station {
        None => {
            walk(&mut world.crew[s], input, tuning.deck.walk_speed);
            if pressed.a {
                let taken = taken_by_others(world, seat);
                let sailor = &world.crew[s];
                match in_reach(&world.ships[0], sailor.deck, sailor.pos, tuning.deck.reach, &taken) {
                    Some(Reach::Ladder) => {
                        let sailor = &mut world.crew[s];
                        sailor.deck = match sailor.deck {
                            Deck::Upper => Deck::Lower,
                            Deck::Lower => Deck::Upper,
                        };
                        events.push(Event::ChangedDeck { seat, deck: sailor.deck });
                    }
                    Some(Reach::Helm) => {
                        world.crew[s].station = Some(Station::Helm);
                        events.push(Event::TookHelm { seat });
                    }
                    Some(Reach::Gun(i)) => {
                        world.crew[s].station = Some(Station::Gun(i));
                        events.push(Event::MannedGun { seat, gun: i });
                    }
                    Some(Reach::Pump) => {
                        world.crew[s].station = Some(Station::Pump);
                        events.push(Event::Pumping { seat });
                    }
                    Some(Reach::Mend(job)) => {
                        world.crew[s].station = Some(Station::Mend(job));
                        events.push(Event::Mending { seat, job });
                    }
                    None => {}
                }
            }
        }
        Some(Station::Helm) => {
            let ship = &mut world.ships[0];
            ship.rudder = input.axis_x();
            if pressed.up && ship.sail < 2 {
                ship.sail += 1;
            }
            if pressed.down && ship.sail > 0 {
                ship.sail -= 1;
            }
            if pressed.a {
                // The captain's order to the gun crews: hold, or fire as she bears.
                ship.order = ship.order.toggled();
                events.push(Event::Ordered { seat, order: ship.order });
            }
            if pressed.start {
                // And the shot they load next.
                ship.shot = ship.shot.next();
                events.push(Event::ChoseShot { seat, gun: None, shot: ship.shot });
            }
            if pressed.b {
                ship.rudder = 0.0;
                leave(world, seat, events);
            }
        }
        Some(Station::Gun(i)) => {
            let g = &tuning.gunnery;
            let gun = &mut world.ships[0].guns[i as usize];
            let arc = angle::rad(g.arc_deg);
            gun.train = (gun.train + input.axis_x() * angle::rad(g.train_rate) * DT).clamp(-arc, arc);
            let (lo, hi) = (angle::rad(g.elev_min_deg), angle::rad(g.elev_max_deg));
            gun.elevation = (gun.elevation - input.axis_y() * angle::rad(g.elev_rate) * DT).clamp(lo, hi);
            if pressed.start {
                // The next shot: a gun loaded with another is drawn and loaded afresh.
                let shot = gun.next_shot.next();
                gunnery::choose_shot(gun, shot, &tuning);
                events.push(Event::ChoseShot { seat, gun: Some(i), shot });
            }
            if pressed.a {
                gunnery::fire(world, 0, i, events);
            }
            if pressed.b {
                leave(world, seat, events);
            }
        }
        Some(Station::Pump | Station::Mend(_)) => {
            // She works where she stands until the job is done or she leaves:
            // `damage::step` counts her.
            if pressed.b {
                leave(world, seat, events);
            }
        }
    }
}

/// A sailor steps back from her station to where it is worked from. One at
/// the pumps or a job stays where she stood.
pub fn leave(world: &mut World, seat: u32, events: &mut Vec<Event>) {
    let sailor = &mut world.crew[seat as usize];
    sailor.pos = match sailor.station {
        Some(Station::Gun(i)) => gun_stand(i),
        Some(Station::Helm) => HELM,
        _ => sailor.pos,
    };
    sailor.station = None;
    events.push(Event::LeftStation { seat });
}

/// Walks a sailor on her deck. The deck view shows the ship bow to the right,
/// so right walks forward and up walks to port.
fn walk(sailor: &mut Sailor, input: &Input, speed: f32) {
    let dir = vec2(input.axis_x(), input.axis_y());
    if dir.x == 0.0 && dir.y == 0.0 {
        sailor.stride = 0;
        return;
    }
    let step = dir.normalized() * (speed * DT);
    let x = (sailor.pos.x + step.x).clamp(WALK_AFT, WALK_FORE);
    let half = walk_half_width(x);
    let y = (sailor.pos.y + step.y).clamp(-half, half);
    sailor.pos = vec2(x, y);
    sailor.facing = dir.angle();
    sailor.stride = sailor.stride.wrapping_add(1);
}

/// Which side a gun is on, for her view.
pub fn board_of(i: u32) -> Board {
    gunnery::mount(i).board
}
