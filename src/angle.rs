//! Angles: radians in the state, degrees and compass bearings in the tuning.
//!
//! A world angle is the engine's: 0 points east (+x), and it grows clockwise on
//! screen, since +y is south. A compass bearing is 0 north, 90 east. A relative
//! bearing is from the bow, clockwise: +π/2 is the starboard beam, −π/2 the port.

pub use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Degrees to radians.
pub fn rad(deg: f32) -> f32 {
    deg * (PI / 180.0)
}

/// Radians to degrees.
pub fn deg(rad: f32) -> f32 {
    rad * (180.0 / PI)
}

/// An angle brought into −π..π.
pub fn wrap(a: f32) -> f32 {
    let w = a - TAU * ((a + PI) / TAU).floor();
    // The floor can leave exactly π's neighbour above π by rounding.
    if w > PI { w - TAU } else if w < -PI { w + TAU } else { w }
}

/// A compass bearing in degrees to a world angle.
pub fn from_compass(compass_deg: f32) -> f32 {
    wrap(rad(compass_deg - 90.0))
}

/// A world angle to a compass bearing in degrees, 0 to 360.
pub fn to_compass(a: f32) -> f32 {
    let c = deg(a) + 90.0;
    c - 360.0 * (c / 360.0).floor()
}
