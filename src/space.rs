//! Points and directions in three axes, and turning between the world and a
//! ship's own frame.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

/// A point or a velocity: x east, y south, z up, in metres or metres a second.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl V3 {
    pub const fn new(x: f32, y: f32, z: f32) -> V3 {
        V3 { x, y, z }
    }

    /// The point on the sea's plane under this one.
    pub fn flat(self) -> Vec2 {
        vec2(self.x, self.y)
    }

    pub fn plus(self, o: V3) -> V3 {
        V3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }

    pub fn scale(self, s: f32) -> V3 {
        V3::new(self.x * s, self.y * s, self.z * s)
    }
}

/// `v` turned by `a` radians, clockwise on screen.
pub fn rotate(v: Vec2, a: f32) -> Vec2 {
    let (s, c) = trig::sin_cos(a);
    vec2(v.x * c - v.y * s, v.x * s + v.y * c)
}

/// A world point in the frame of a ship at `pos` heading `heading`: +x toward
/// her bow, +y toward her starboard side.
pub fn to_local(p: Vec2, pos: Vec2, heading: f32) -> Vec2 {
    rotate(p - pos, -heading)
}

/// A point of a ship's frame in the world.
pub fn to_world(local: Vec2, pos: Vec2, heading: f32) -> Vec2 {
    rotate(local, heading) + pos
}
