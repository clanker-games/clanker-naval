//! Damage below the line, aloft and at the guns, and the crew's repairs.
//!
//! A shot in the hull low enough springs a leak. Water comes in through every
//! leak and her pumps take some out; the water slows her, and lying on the
//! side of the holes it lists her, which lifts one battery, dips the other and
//! at last shuts the low side's gun ports. Enough water founders her. Chain in
//! the rigging cuts the nearest mast's, until that mast goes by the board and
//! her sail with it. A shot in the hull at a gun's height may dismount her.
//!
//! Every ship mends by the same rules: her repair parties, a pool of the
//! computer's like her gun crews, each work one job, the worst first; on the
//! crew's ship a seat may work a job himself, beside a party or in its place,
//! or man the pumps.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::angle;
use crate::crew::{self, Deck, Station};
use crate::gun_crews;
use crate::gunnery::{self, Board, GUNS, SLOT_X};
use crate::sailing::{Ship, Side};
use crate::tuning::Tuning;
use crate::{Event, World};

/// The most leaks a ship keeps open at once: a hit below the line past them
/// holes her and lets in no more.
pub const LEAKS: usize = 8;
/// Her masts, fore to aft, and where each stands, metres forward of her
/// middle, from the deck plan the sprites are drawn to.
pub const MASTS: usize = 3;
pub const MAST_X: [f32; MASTS] = [9.8, -2.45, -14.7];
pub const MAST_NAMES: [&str; MASTS] = ["FOREMAST", "MAINMAST", "MIZZEN"];
/// Where the rigging of a mast is worked from, beside its foot on the weather
/// deck, to port.
pub const MAST_WORK_Y: f32 = -2.2;
/// The chain pumps, on the gun deck abaft the mainmast.
pub const PUMP: Vec2 = vec2(-6.0, 0.0);

/// A shot hole at her waterline, letting the sea in.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Leak {
    pub id: u32,
    /// Metres forward of her middle, inside the length the gun deck is walked.
    pub along: f32,
    pub board: Board,
    /// Seconds of work done on plugging her.
    pub work: f32,
}

/// One of her masts with its yards, sails and rigging.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Mast {
    /// Cuts in its rigging not yet spliced.
    pub cuts: u32,
    /// Gone by the board; and whether a jury mast stands in its place.
    pub down: bool,
    pub jury: bool,
    /// Seconds of work done on the job it needs now.
    pub work: f32,
}

impl Mast {
    /// The share of its sail it still gives.
    pub fn power(&self, tuning: &Tuning) -> f32 {
        let base = match (self.down, self.jury) {
            (false, _) => 1.0,
            (true, true) => tuning.damage.jury_power,
            (true, false) => 0.0,
        };
        base * (1.0 - self.cuts as f32 * tuning.ship.rig_cut).max(0.0)
    }

    /// Whether something stands there for chain to cut.
    pub fn standing(&self) -> bool {
        !self.down || self.jury
    }

    /// Whether it needs a jury rig: down with none.
    pub fn wants_jury(&self) -> bool {
        self.down && !self.jury
    }
}

/// A piece of work a ship's people can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Job {
    /// Plug the leak with this id.
    Leak(u32),
    /// Remount a dismounted gun.
    Gun(u32),
    /// Jury-rig a fallen mast, or splice a cut in a mast's rigging.
    Mast(u32),
}

/// The water in her, as a share of what founders her.
pub fn water(ship: &Ship) -> f32 {
    ship.water[0] + ship.water[1]
}

/// Her list from the water lying on one side, radians, + to starboard as her
/// roll has it.
pub fn list(ship: &Ship, tuning: &Tuning) -> f32 {
    angle::rad(tuning.damage.list_deg) * (ship.water[1] - ship.water[0])
}

/// Whether gun `i`'s port is shut because she lists so far that side is down
/// near the sea: only the gun deck's, on the low side.
pub fn awash(ship: &Ship, i: u32, tuning: &Tuning) -> bool {
    let m = gunnery::mount(i);
    if m.deck != Deck::Lower {
        return false;
    }
    let l = list(ship, tuning);
    l.abs() > angle::rad(tuning.damage.awash_deg) && (l > 0.0) == (m.board == Board::Starboard)
}

/// Whether gun `i` of a ship can fire at all: mounted, and her port open.
pub fn can_fire(ship: &Ship, i: u32, tuning: &Tuning) -> bool {
    !ship.guns[i as usize].dismounted && !awash(ship, i, tuning)
}

/// The share of her sail power her masts and rigging still give.
pub fn sail_power(ship: &Ship, tuning: &Tuning) -> f32 {
    let d = &tuning.damage;
    let power: f32 = ship.masts.iter().zip(d.mast_share).map(|(mast, share)| share * mast.power(tuning)).sum();
    power.clamp(tuning.ship.rig_floor, 1.0)
}

/// The share of her speed the water in her leaves.
pub fn water_speed(ship: &Ship, tuning: &Tuning) -> f32 {
    (1.0 - tuning.damage.water_drag * water(ship)).max(0.0)
}

/// What one shot did beyond its hit: a round or chain shot in ship `k`'s hull
/// at `local` (her frame) and `up` metres above the sea. Low, it springs a
/// leak; at a gun's height beside a gun, it may dismount her.
pub fn hull_hit(world: &mut World, k: usize, local: Vec2, up: f32, events: &mut Vec<Event>) {
    let d = world.tuning.damage.clone();
    let g = world.tuning.gunnery.clone();
    let board = if local.y < 0.0 { Board::Port } else { Board::Starboard };
    if up <= d.waterline {
        if world.ships[k].leaks.len() < LEAKS {
            let id = world.ids.next_id();
            let along = local.x.clamp(crew::WALK_AFT + 0.5, crew::WALK_FORE - 0.5);
            let ship = &mut world.ships[k];
            ship.leaks.push(Leak { id, along, board, work: 0.0 });
            events.push(Event::Holed { ship: ship.id, leak: id, along });
        }
        return;
    }
    let deck = if up >= (g.height_upper + g.height_lower) / 2.0 { Deck::Upper } else { Deck::Lower };
    let height = if deck == Deck::Upper { g.height_upper } else { g.height_lower };
    if (up - height).abs() > 1.5 {
        return;
    }
    let ship = &world.ships[k];
    let Some(gun) = (0..GUNS)
        .filter(|i| {
            let m = gunnery::mount(*i);
            m.deck == deck && m.board == board && (SLOT_X[m.slot as usize] - local.x).abs() <= d.gun_reach
        })
        .find(|i| !ship.guns[*i as usize].dismounted)
    else {
        return;
    };
    if world.rng.range_f32(0.0, 1.0) >= d.gun_hit_chance {
        return;
    }
    let ship = &mut world.ships[k];
    let gun_state = &mut ship.guns[gun as usize];
    gun_state.dismounted = true;
    gun_state.mend = 0.0;
    let (ship_id, ours) = (ship.id, ship.side == Side::Ours);
    events.push(Event::Dismounted { ship: ship_id, gun });
    // A seat that manned her is thrown clear and stands beside her.
    if ours {
        for seat in 0..world.crew.len() as u32 {
            if world.crew[seat as usize].station == Some(Station::Gun(gun)) {
                crew::leave(world, seat, events);
            }
        }
    }
}

/// Chain in ship `k`'s rigging at `along` metres forward of her middle cuts
/// the rigging of the nearest mast standing; enough cuts and it goes.
pub fn rigging_hit(ship: &mut Ship, along: f32, tuning: &Tuning, events: &mut Vec<Event>) {
    let Some(m) = (0..MASTS)
        .filter(|m| ship.masts[*m].standing())
        .min_by(|a, b| (MAST_X[*a] - along).abs().total_cmp(&(MAST_X[*b] - along).abs()).then(a.cmp(b)))
    else {
        return;
    };
    let mast = &mut ship.masts[m];
    mast.cuts += 1;
    if mast.cuts >= tuning.damage.mast_cuts.max(1) {
        *mast = Mast { cuts: 0, down: true, jury: false, work: 0.0 };
        events.push(Event::MastLost { ship: ship.id, mast: m as u32 });
    }
}

/// The work she has, the worst first: leaks, fallen masts, dismounted guns
/// (the side she fights first), then cut rigging.
pub fn jobs(ship: &Ship) -> Vec<Job> {
    let mut jobs: Vec<Job> = ship.leaks.iter().map(|l| Job::Leak(l.id)).collect();
    jobs.extend((0..MASTS).filter(|m| ship.masts[*m].wants_jury()).map(|m| Job::Mast(m as u32)));
    let engaged = ship.engaged;
    let guns = gun_crews::guns_of(engaged).chain(gun_crews::guns_of(gun_crews::other(engaged)));
    jobs.extend(guns.filter(|i| ship.guns[*i as usize].dismounted).map(Job::Gun));
    jobs.extend(
        (0..MASTS).filter(|m| !ship.masts[*m].wants_jury() && ship.masts[*m].cuts > 0).map(|m| Job::Mast(m as u32)),
    );
    jobs
}

/// Whether a job still wants doing.
pub fn needed(ship: &Ship, job: Job) -> bool {
    match job {
        Job::Leak(id) => ship.leaks.iter().any(|l| l.id == id),
        Job::Gun(i) => ship.guns.get(i as usize).is_some_and(|g| g.dismounted),
        Job::Mast(m) => ship.masts.get(m as usize).is_some_and(|mast| mast.wants_jury() || mast.cuts > 0),
    }
}

/// Where a job is worked: the deck and the place in her frame.
pub fn place(ship: &Ship, job: Job) -> Option<(Deck, Vec2)> {
    match job {
        Job::Leak(id) => {
            let leak = ship.leaks.iter().find(|l| l.id == id)?;
            let x = leak.along;
            Some((Deck::Lower, vec2(x, leak.board.sign() * crew::walk_half_width(x))))
        }
        Job::Gun(i) => Some((gunnery::mount(i).deck, crew::gun_stand(i))),
        Job::Mast(m) => Some((Deck::Upper, vec2(MAST_X[m as usize], MAST_WORK_Y))),
    }
}

/// Seconds of one worker the job takes, and how far it has come, 0 to 1.
pub fn progress(ship: &Ship, job: Job, tuning: &Tuning) -> f32 {
    let d = &tuning.damage;
    let (work, time) = match job {
        Job::Leak(id) => (ship.leaks.iter().find(|l| l.id == id).map_or(0.0, |l| l.work), d.plug_time),
        Job::Gun(i) => (ship.guns[i as usize].mend, d.remount_time),
        Job::Mast(m) => {
            let mast = &ship.masts[m as usize];
            (mast.work, if mast.wants_jury() { d.jury_time } else { d.splice_time })
        }
    };
    (work / time.max(DT)).clamp(0.0, 1.0)
}

/// The jobs ship `k`'s repair parties work this step: the worst first, one
/// party a job, leaving out any a seat works.
pub fn party_jobs(world: &World, k: usize) -> Vec<Job> {
    let ship = &world.ships[k];
    if ship.struck {
        return Vec::new();
    }
    let by_seat = seat_jobs(world, k);
    jobs(ship).into_iter().filter(|j| !by_seat.contains(j)).take(ship.parties as usize).collect()
}

/// The jobs seats aboard work on ship `k`: only the crew's own ship has seats.
fn seat_jobs(world: &World, k: usize) -> Vec<Job> {
    if k != 0 {
        return Vec::new();
    }
    world
        .crew
        .iter()
        .filter(|s| s.aboard)
        .filter_map(|s| match s.station {
            Some(Station::Mend(job)) => Some(job),
            _ => None,
        })
        .collect()
}

/// How many seats work the crew's ship's pumps.
fn seats_pumping(world: &World, k: usize) -> u32 {
    if k != 0 {
        return 0;
    }
    world.crew.iter().filter(|s| s.aboard && s.station == Some(Station::Pump)).count() as u32
}

/// One step of every ship's flooding and mending.
pub fn step(world: &mut World, events: &mut Vec<Event>) {
    for k in 0..world.ships.len() {
        if world.ships[k].struck {
            continue;
        }
        mend(world, k, events);
        let pumps = seats_pumping(world, k);
        flood(&mut world.ships[k], pumps, &world.tuning, events);
    }
    // A seat whose job is done steps back from it.
    for seat in 0..world.crew.len() as u32 {
        if let Some(Station::Mend(job)) = world.crew[seat as usize].station
            && !needed(&world.ships[0], job)
        {
            crew::leave(world, seat, events);
        }
    }
}

/// Water in through her leaks and out by her pumps; enough founders her.
pub fn flood(ship: &mut Ship, seats_pumping: u32, tuning: &Tuning, events: &mut Vec<Event>) {
    let d = &tuning.damage;
    for leak in &ship.leaks {
        let side = usize::from(leak.board == Board::Starboard);
        ship.water[side] += d.leak_rate * DT;
    }
    let total = water(ship);
    if total > 0.0 {
        let out = ((d.pump_rate + d.pump_seat * seats_pumping as f32) * DT).min(total);
        for w in &mut ship.water {
            *w = (*w - out * *w / total).max(0.0);
        }
    }
    let total = water(ship);
    if total >= 1.0 {
        for w in &mut ship.water {
            *w /= total;
        }
        ship.struck = true;
        events.push(Event::Foundered { ship: ship.id });
        events.push(Event::Struck { ship: ship.id });
    }
}

/// One step of the work on ship `k`: each job by the seats at it and the
/// party on it, if any, a second of work a worker each second.
fn mend(world: &mut World, k: usize, events: &mut Vec<Event>) {
    let mut workers: Vec<(Job, f32)> = Vec::new();
    for job in seat_jobs(world, k).into_iter().chain(party_jobs(world, k)) {
        match workers.iter_mut().find(|(j, _)| *j == job) {
            Some((_, n)) => *n += 1.0,
            None => workers.push((job, 1.0)),
        }
    }
    let d = world.tuning.damage.clone();
    let ship = &mut world.ships[k];
    for (job, n) in workers {
        let done = match job {
            Job::Leak(id) => {
                let Some(at) = ship.leaks.iter().position(|l| l.id == id) else { continue };
                ship.leaks[at].work += n * DT;
                let done = ship.leaks[at].work >= d.plug_time;
                if done {
                    ship.leaks.remove(at);
                }
                done
            }
            Job::Gun(i) => {
                let gun = &mut ship.guns[i as usize];
                if !gun.dismounted {
                    continue;
                }
                gun.mend += n * DT;
                let done = gun.mend >= d.remount_time;
                if done {
                    gun.dismounted = false;
                    gun.mend = 0.0;
                }
                done
            }
            Job::Mast(m) => {
                let mast = &mut ship.masts[m as usize];
                if !mast.wants_jury() && mast.cuts == 0 {
                    continue;
                }
                mast.work += n * DT;
                let time = if mast.wants_jury() { d.jury_time } else { d.splice_time };
                let done = mast.work >= time;
                if done {
                    if mast.wants_jury() {
                        mast.jury = true;
                    } else {
                        mast.cuts -= 1;
                    }
                    mast.work = 0.0;
                }
                done
            }
        };
        if done {
            events.push(Event::Repaired { ship: ship.id, job });
        }
    }
}

/// How the HUD names a job, for the prompt in reach of it.
pub fn job_name(ship: &Ship, job: Job) -> String {
    match job {
        Job::Leak(_) => "PLUG THE SHOT HOLE".to_string(),
        Job::Gun(_) => "REMOUNT THE GUN".to_string(),
        Job::Mast(m) => {
            let name = MAST_NAMES[m as usize];
            if ship.masts[m as usize].wants_jury() {
                format!("JURY-RIG THE {name}")
            } else {
                format!("SPLICE THE {name} RIGGING")
            }
        }
    }
}

/// How the HUD names it being done.
pub fn job_doing(ship: &Ship, job: Job) -> &'static str {
    match job {
        Job::Leak(_) => "PLUGGING",
        Job::Gun(_) => "REMOUNTING",
        Job::Mast(m) if ship.masts[m as usize].wants_jury() => "JURY-RIGGING",
        Job::Mast(_) => "SPLICING",
    }
}
