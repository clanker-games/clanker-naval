//! The numbers a person tunes while watching. `tuning.toml` is the only place
//! their values live; a table a system.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    /// The scenario frame 0 is: see `scenarios.rs`.
    pub start: String,
    pub sea: Sea,
    pub ship: ShipTuning,
    pub gunnery: Gunnery,
    pub view: View,
    pub deck: DeckTuning,
    pub crew: CrewTuning,
    pub enemy: EnemyTuning,
}

impl Default for Tuning {
    /// The embedded `tuning.toml`. Panics if that file is not a complete tuning,
    /// which any test that makes a world would catch.
    fn default() -> Self {
        match parse_tuning(include_str!("../tuning.toml")) {
            Ok(tuning) => tuning,
            Err(error) => panic!("tuning.toml: {error}"),
        }
    }
}

/// The wind, one for the whole battle in M1.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sea {
    /// Where the wind blows from, compass degrees.
    pub wind_from: f32,
    /// Its strength, metres a second.
    pub wind_speed: f32,
    /// The wind at which a ship makes her `top_speed`.
    pub wind_ref: f32,
}

/// How a ship sails and how she is built. Every ship sails by these.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShipTuning {
    /// Speed at full sail on her best point in the reference wind, m/s.
    pub top_speed: f32,
    /// Seconds to make up most of the gap to the speed the wind gives.
    pub accel_time: f32,
    /// Degrees a second at full rudder at top speed.
    pub turn_rate: f32,
    /// The share of the turn rate left with no way on her.
    pub turn_at_rest: f32,
    /// The share of top speed for each sail setting: furled, battle, full.
    pub sail_factor: [f32; 3],
    /// Speed share by angle off the wind, `[degrees, share]`, rising degrees,
    /// 0 head to wind and 180 dead before it.
    pub polar: Vec<[f32; 2]>,
    /// Her hull as a box for hits: length, beam, and how high her side stands.
    pub hull_length: f32,
    pub hull_beam: f32,
    pub freeboard: f32,
    /// The roll: its size in degrees each way, and its period in seconds.
    pub roll_deg: f32,
    pub roll_period: f32,
    /// Hull hits until she strikes.
    pub hits_to_strike: u32,
    /// Her masts, yards and sails as a box a chain shot can cut: its length,
    /// its width across her, and how high her mastheads stand above the sea.
    /// It starts at her freeboard.
    pub rig_length: f32,
    pub rig_beam: f32,
    pub rig_height: f32,
    /// The share of her sail power each rigging hit takes, and the least she
    /// keeps however cut up she is.
    pub rig_cut: f32,
    pub rig_floor: f32,
    /// The gun crews of the crew's ship, one a gun when whole.
    pub crews: u32,
    /// Seconds a gun crew takes to cross to a gun on the other side.
    pub shift_time: f32,
    /// Grape balls into her that cost her one gun crew.
    pub grape_per_crew: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gunnery {
    /// Muzzle speed of a round shot, m/s. No air drag in M1.
    pub muzzle_speed: f32,
    pub gravity: f32,
    /// How far a gun trains each way from her beam, degrees.
    pub arc_deg: f32,
    pub elev_min_deg: f32,
    pub elev_max_deg: f32,
    /// Degrees a second, held.
    pub train_rate: f32,
    pub elev_rate: f32,
    /// Seconds from a shot to loaded again.
    pub reload: f32,
    /// The height of each deck's guns above the sea, metres.
    pub height_upper: f32,
    pub height_lower: f32,
    /// Seconds before a shell that has hit nothing is dropped.
    pub shell_life: f32,
    /// Chain and grape leave the gun slower than round shot: their share of
    /// `muzzle_speed`.
    pub chain_speed: f32,
    pub grape_speed: f32,
    /// Grape: the balls a charge holds, and how wide they spread each way,
    /// degrees.
    pub grape_balls: u32,
    pub grape_spread_deg: f32,
}

/// The gun view: looking out along a gun's beam.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    /// The view's width in degrees of bearing, centred on the beam.
    pub width_deg: f32,
    /// Vertical pixels a radian over horizontal ones: 1 is true perspective.
    pub vertical_scale: f32,
    /// Where the horizon sits on the canvas, and the eye's height, by deck.
    pub horizon_upper: f32,
    pub horizon_lower: f32,
    pub eye_upper: f32,
    pub eye_lower: f32,
    /// Apparent size times this picks the range ladder's step: 1 is true.
    pub ladder_scale: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckTuning {
    /// Walking speed, m/s.
    pub walk_speed: f32,
    /// How near a station must be to work it, metres.
    pub reach: f32,
}

/// The computer's captain and her crew pool.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnemyTuning {
    /// She closes past `far` metres and opens inside `near`; between them she
    /// steers to bring the crew's ship abeam.
    pub near: f32,
    pub far: f32,
    /// The range she fights at: she edges in beyond it and out inside it.
    pub range: f32,
    /// Her sails: 0 furled, 1 battle, 2 full.
    pub sail: u8,
    /// Her gun crews: a pool that works one side's guns and crosses to the
    /// other when the fight does.
    pub crews: u32,
    /// Her crews' error, as `[crew]` has ours.
    pub error_train_deg: f32,
    pub error_elev_deg: f32,
    /// Her shot by range: grape inside `grape_range` metres, chain from her
    /// upper battery inside `chain_range`, round shot beyond.
    pub grape_range: f32,
    pub chain_range: f32,
}

/// The AI gun crews that work the guns no seat mans.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrewTuning {
    /// How high up the enemy's side a crew aims, metres above the sea, and how
    /// high into her rigging with chain shot.
    pub aim_height: f32,
    pub chain_aim_height: f32,
    /// The widest error of a crew's lay, each way, degrees of train and of
    /// elevation: drawn afresh for every shot.
    pub error_train_deg: f32,
    pub error_elev_deg: f32,
    /// How near her lay a gun must be before her crew fires, degrees.
    pub lay_tolerance_deg: f32,
}
