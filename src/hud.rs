//! The palette's colors as code uses them, and the HUD's text.

use engine::prelude::*;

pub const INK: Color = Color::hex(0x0d0e18);
pub const FOAM: Color = Color::hex(0xf4efdf);
pub const SEA: [Color; 7] = [
    Color::hex(0x08142a),
    Color::hex(0x0e2440),
    Color::hex(0x15395a),
    Color::hex(0x1d5274),
    Color::hex(0x2a6e8c),
    Color::hex(0x4f97a6),
    Color::hex(0x9ccbc2),
];
pub const SMOKE: [Color; 4] = [
    Color::hex(0x24232e),
    Color::hex(0x43424f),
    Color::hex(0x6c6a76),
    Color::hex(0xa39f9f),
];
pub const WOOD: [Color; 4] = [
    Color::hex(0x2b1a1b),
    Color::hex(0x4d2e24),
    Color::hex(0x774a2f),
    Color::hex(0xa7743f),
];
pub const SAIL: [Color; 3] = [Color::hex(0x8f8676), Color::hex(0xc8bea5), Color::hex(0xe9e1c8)];
pub const RED: [Color; 3] = [Color::hex(0x4c1726), Color::hex(0x962c30), Color::hex(0xcd4a37)];
pub const ORANGE: Color = Color::hex(0xec8a2e);
pub const YELLOW: Color = Color::hex(0xffd662);
pub const BRASS: [Color; 2] = [Color::hex(0x6b461f), Color::hex(0xb5822f)];
pub const NAVY: [Color; 2] = [Color::hex(0x1b2546), Color::hex(0x33497c)];

/// A line of HUD text with a dark shadow under it, so it reads on sea and sky.
pub fn text(d: &mut DrawList, pos: Vec2, s: impl Into<String>, color: Color) {
    let s = s.into();
    d.text(pos + vec2(1.0, 1.0), s.clone(), INK).tag("hud", 0);
    d.text(pos, s, color).tag("hud", 0);
}

/// Larger text, for a moment that matters.
pub fn big(d: &mut DrawList, center_x: f32, y: f32, s: &str, color: Color) {
    let w = s.len() as f32 * 16.0;
    let pos = vec2((center_x - w / 2.0).round(), y);
    d.text_scaled(pos + vec2(2.0, 2.0), s.to_string(), 2, INK).tag("hud", 1);
    d.text_scaled(pos, s.to_string(), 2, color).tag("hud", 1);
}

/// A panel behind HUD text.
pub fn panel(d: &mut DrawList, rect: Rect) {
    d.rect(rect, Color::rgba(13, 14, 24, 170)).tag("hud", 2);
}

/// A compass bearing as three digits.
pub fn bearing3(compass: f32) -> String {
    let c = compass.round() as i32 % 360;
    format!("{c:03}")
}

/// A compass point for a bearing, of the eight.
pub fn point8(compass: f32) -> &'static str {
    const NAMES: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let i = ((compass + 22.5) / 45.0).floor() as i32;
    NAMES[i.rem_euclid(8) as usize]
}
