//! Clanker Naval: a crew sails a ship of the line and fights her guns.
//!
//! `World` is the whole state. Its step runs each system in a fixed order, and
//! its draw shows each seat the deck it stands on or the gun it mans. The battle
//! is deterministic and cheap, because co-op plays it by rollback, which may
//! step one frame up to twelve times.
//!
//! The world is in metres and seconds: +x east, +y south, z up from the sea. An
//! angle is in radians, clockwise on screen from east, as the engine has it; the
//! tuning speaks compass degrees and degrees.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

pub mod angle;
pub mod crew;
pub mod damage;
pub mod deck_view;
pub mod gun_crews;
pub mod gun_view;
pub mod gunnery;
pub mod hud;
pub mod sailing;
pub mod scenarios;
pub mod space;
pub mod tuning;

pub use crew::{Deck, Sailor, Station};
pub use damage::Job;
pub use gun_crews::Order;
pub use gunnery::{Effect, EffectKind, Gun, GunCrew, Shell, Shot};
pub use sailing::Ship;
pub use space::V3;
pub use tuning::Tuning;

/// The canvas, 640 by 360.
pub const SCREEN_W: f32 = 640.0;
pub const SCREEN_H: f32 = 360.0;

/// The seats of a match: a crew of up to four friends. A seat no one plays
/// holds no sailor; the guns no one mans are worked by AI gun crews.
pub const SEATS: u32 = 4;

/// Facts a step emits.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// A seat's sailor came on deck, or went below and left the crew.
    Mustered { seat: u32 },
    WentBelow { seat: u32 },
    /// A seat took a gun, the helm, or went up or down a ladder.
    MannedGun { seat: u32, gun: u32 },
    TookHelm { seat: u32 },
    /// A seat manned the pumps, or set to a job of repair.
    Pumping { seat: u32 },
    Mending { seat: u32, job: Job },
    LeftStation { seat: u32 },
    ChangedDeck { seat: u32, deck: Deck },
    /// The seat at the helm gave the gun crews an order.
    Ordered { seat: u32, order: Order },
    /// A gun captain named his gun's next shot, or the captain at the helm
    /// named the gun crews'.
    ChoseShot { seat: u32, gun: Option<u32>, shot: Shot },
    /// A gun fired: its first shell, of several for grape.
    Fired { ship: u32, gun: u32, shell: u32, shot: Shot },
    /// A shell fell in the sea, `range` metres from where it was fired.
    Splash { shell: u32, x: f32, y: f32, range: f32 },
    /// A shell struck a ship's hull, at a point in her own frame: `along` metres
    /// aft (−) or forward (+) of her middle, `up` metres above the sea. Round
    /// and chain count to her striking; grape does not.
    Hit { shell: u32, ship: u32, along: f32, up: f32, shot: Shot },
    /// Chain shot cut a ship's rigging, at a point in her frame.
    Rigging { shell: u32, ship: u32, along: f32, up: f32 },
    /// Grape cost a ship one of her gun crews: the one at `gun`, or one not at
    /// a gun.
    CrewLost { ship: u32, gun: Option<u32> },
    /// A gun crew of a ship reached a gun on her other side.
    CrewShifted { ship: u32, gun: u32 },
    /// A shot below her waterline sprang a leak, `along` metres forward of
    /// her middle.
    Holed { ship: u32, leak: u32, along: f32 },
    /// A shot knocked one of her guns off its carriage.
    Dismounted { ship: u32, gun: u32 },
    /// Chain cut the last of a mast's rigging and it went by the board: 0 the
    /// foremast, 1 the main, 2 the mizzen.
    MastLost { ship: u32, mast: u32 },
    /// Her people finished a job: a leak plugged, a gun remounted, a mast
    /// jury-rigged or a cut spliced.
    Repaired { ship: u32, job: Job },
    /// The water in her rose past what she can float with.
    Foundered { ship: u32 },
    /// A ship took her last hit, or foundered, and struck her colours.
    Struck { ship: u32 },
}

/// The whole state of the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub rng: Rng,
    pub tuning: Tuning,
    /// Steps since frame 0.
    pub tick: u64,
    pub ids: Ids,
    /// The ships, in the order they were made. `ships[0]` is the crew's own.
    pub ships: Vec<Ship>,
    /// One sailor a seat, in seat order, aboard or not.
    pub crew: Vec<Sailor>,
    pub shells: Vec<Shell>,
    pub effects: Vec<Effect>,
    /// Each seat's input of the last step, for `newly_pressed`.
    pub prev_inputs: Vec<Input>,
}

impl World {
    /// The crew's own ship.
    pub fn own_ship(&self) -> &Ship {
        &self.ships[0]
    }

    /// The ship with this id, if she is still in the state.
    pub fn ship(&self, id: u32) -> Option<&Ship> {
        self.ships.iter().find(|ship| ship.id == id)
    }

    /// The sailor of a seat.
    pub fn sailor(&self, seat: u32) -> &Sailor {
        &self.crew[seat as usize]
    }
}

impl Game for World {
    const NAME: &'static str = "naval";
    const TITLE: &'static str = "Naval";
    const ICON: Option<&'static [u8]> = Some(include_bytes!("../icon.png"));
    const CANVAS_SIZE: (u32, u32) = (640, 360);
    const PLAYERS: u32 = SEATS;
    const NETCODE: Netcode = Netcode::Rollback;

    /// Every file in `assets/`, embedded. A test fails on a file there that this
    /// list leaves out.
    const ASSETS: &'static [AssetFile<'static>] = &[
        AssetFile { name: "palette.txt", bytes: include_bytes!("../assets/palette.txt") },
        AssetFile { name: "ships.sprites", bytes: include_bytes!("../assets/ships.sprites") },
        AssetFile { name: "decks.sprites", bytes: include_bytes!("../assets/decks.sprites") },
        AssetFile { name: "kit.sprites", bytes: include_bytes!("../assets/kit.sprites") },
    ];

    type Tuning = Tuning;
    type Event = Event;
    type Frame = DrawList;

    fn new(seed: u64, tuning: Tuning) -> Self {
        let mut world = World {
            rng: Rng::new(seed),
            tuning,
            tick: 0,
            ids: Ids::default(),
            ships: Vec::new(),
            crew: Vec::new(),
            shells: Vec::new(),
            effects: Vec::new(),
            prev_inputs: vec![Input::NONE; SEATS as usize],
        };
        let start = world.tuning.start.clone();
        scenarios::build(&mut world, &start);
        world
    }

    fn step(&mut self, input: &Input, events: &mut Vec<Event>) {
        self.step_players(&[*input], events);
    }

    fn step_players(&mut self, inputs: &[Input], events: &mut Vec<Event>) {
        self.tick += 1;
        // Every seat acts, in seat order, on the ships as they stood.
        for seat in 0..self.crew.len() {
            let input = inputs.get(seat).copied().unwrap_or(Input::AWAY);
            let prev = self.prev_inputs[seat];
            crew::act(self, seat as u32, &input, &prev, events);
            self.prev_inputs[seat] = input;
        }
        // The AI gun crews work every gun no seat mans.
        gun_crews::work(self, events);
        // The computer's helms, then every ship sails by the same rules.
        sailing::ai_helms(&mut self.ships, &self.tuning);
        for ship in &mut self.ships {
            sailing::sail(ship, &self.tuning);
            gunnery::reload(ship, &self.tuning);
        }
        gunnery::fly_shells(self, events);
        // Every ship floods through her leaks and pumps, and her people mend.
        damage::step(self, events);
        let tick = self.tick;
        self.effects.retain(|effect| !effect.finished(tick));
    }

    fn draw(&self, d: &mut DrawList) {
        self.draw_seat(0, d);
    }

    fn draw_seat(&self, seat: u32, d: &mut DrawList) {
        let Some(sailor) = self.crew.get(seat as usize) else {
            return deck_view::draw(self, seat, d);
        };
        match sailor.station {
            Some(Station::Gun(gun)) => gun_view::draw(self, seat, gun, d),
            _ => deck_view::draw(self, seat, d),
        }
    }

    fn set_tuning(&mut self, tuning: Tuning) {
        self.tuning = tuning;
    }

    /// The launcher's time played (the engine's A226) leaves out a seat not on
    /// deck, which waits for a press, and the sea after a ship has struck: the
    /// battle is over, and only its banner is left.
    fn in_play(&self, seat: u32) -> bool {
        self.crew.get(seat as usize).is_some_and(|sailor| sailor.aboard) && !self.ships.iter().any(|ship| ship.struck)
    }

    fn check_invariants(&self) -> Result<(), String> {
        let g = &self.tuning.gunnery;
        let arc = angle::rad(g.arc_deg) + 1e-4;
        let (lo, hi) = (angle::rad(g.elev_min_deg) - 1e-4, angle::rad(g.elev_max_deg) + 1e-4);
        for ship in &self.ships {
            let at_guns = gun_crews::crews_at_guns(ship);
            if at_guns > ship.crews {
                return Err(format!("ship {} has {at_guns} crews at her guns and only {} alive", ship.id, ship.crews));
            }
            let water = damage::water(ship);
            if ship.water.iter().any(|w| *w < 0.0) || water > 1.0 + 1e-4 {
                return Err(format!("ship {} has water {:?}", ship.id, ship.water));
            }
            if ship.leaks.len() > damage::LEAKS {
                return Err(format!("ship {} has {} leaks", ship.id, ship.leaks.len()));
            }
            if ship.masts.iter().any(|m| m.jury && !m.down) {
                return Err(format!("ship {} has a jury mast where her mast stands", ship.id));
            }
            if ship.scars.len() > gunnery::SCARS {
                return Err(format!("ship {} keeps {} shot holes", ship.id, ship.scars.len()));
            }
            if !(-angle::PI..=angle::PI).contains(&ship.heading) {
                return Err(format!("ship {} has heading {} outside -pi..pi", ship.id, ship.heading));
            }
            for (i, gun) in ship.guns.iter().enumerate() {
                if gun.train.abs() > arc {
                    return Err(format!("ship {} gun {i} is trained {} past its arc", ship.id, gun.train));
                }
                if gun.elevation < lo || gun.elevation > hi {
                    return Err(format!("ship {} gun {i} is at elevation {} outside its limits", ship.id, gun.elevation));
                }
            }
        }
        for sailor in &self.crew {
            if !sailor.aboard {
                if sailor.station.is_some() {
                    return Err(format!("seat {} is not aboard and still works {:?}", sailor.seat, sailor.station));
                }
                continue;
            }
            match sailor.station {
                Some(Station::Gun(i)) if self.ships[0].guns[i as usize].dismounted => {
                    return Err(format!("seat {} mans gun {i}, which is dismounted", sailor.seat));
                }
                Some(Station::Mend(job)) if !damage::needed(&self.ships[0], job) => {
                    return Err(format!("seat {} works {job:?}, which is done", sailor.seat));
                }
                _ => {}
            }
            if let Some(station) = sailor.station
                && station != Station::Pump
                && self.crew.iter().any(|other| other.seat != sailor.seat && other.aboard && other.station == Some(station))
            {
                return Err(format!("seat {} and another seat both work {station:?}", sailor.seat));
            }
            let half = crew::walk_half_width(sailor.pos.x);
            if sailor.pos.y.abs() > half + 1e-3 {
                return Err(format!("seat {} stands at {:?}, off the deck (half width {half})", sailor.seat, sailor.pos));
            }
        }
        if let Some(effect) = self.effects.iter().find(|e| e.finished(self.tick)) {
            return Err(format!("effect {} is finished but still in the state", effect.id));
        }
        Ok(())
    }
}
