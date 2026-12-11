//! The gun view's projection: relative bearing across, port and starboard
//! mirrored, the arc inside a wider view, the range ladder for distance, and
//! elevation up the screen.

mod common;

use common::*;
use engine::prelude::*;
use naval::angle::{self, FRAC_PI_2};
use naval::gun_view::{LADDER, Lens, ladder_step};
use naval::gunnery::{self, Board, mount};
use naval::{SCREEN_W, Tuning};

fn lens(i: u32) -> Lens {
    Lens::new(i, Vec2::ZERO, 0.0, 0.0, &Tuning::default())
}

#[test]
fn a_port_gun_has_the_bow_on_the_right_and_a_starboard_gun_on_the_left() {
    let (port, starboard) = (lens(1), lens(4));
    assert_eq!(mount(1).board, Board::Port);
    assert_eq!(mount(4).board, Board::Starboard);
    // The beam is the middle.
    assert!((port.x_of(-FRAC_PI_2) - SCREEN_W / 2.0).abs() < 1e-3);
    assert!((starboard.x_of(FRAC_PI_2) - SCREEN_W / 2.0).abs() < 1e-3);
    // Toward the bow, 30 degrees forward of each beam.
    let fwd = angle::rad(30.0);
    assert!(port.x_of(-FRAC_PI_2 + fwd) > SCREEN_W / 2.0, "port: the bow is on the right");
    assert!(starboard.x_of(FRAC_PI_2 - fwd) < SCREEN_W / 2.0, "starboard: the bow is on the left");
    // Mirror images, bearing for bearing.
    for d in [-70.0_f32, -45.0, -10.0, 0.0, 15.0, 60.0, 74.0] {
        let p = port.x_of(-FRAC_PI_2 + angle::rad(d));
        let s = starboard.x_of(FRAC_PI_2 - angle::rad(d));
        assert!((p + s - SCREEN_W).abs() < 1e-3, "{d}: {p} and {s}");
    }
}

#[test]
fn the_view_is_wider_than_the_arc_and_holds_all_of_it() {
    let t = Tuning::default();
    let arc = angle::rad(t.gunnery.arc_deg);
    for i in 0..gunnery::GUNS {
        let l = lens(i);
        assert!(l.half_width > arc * 2.0, "the view sees well past the arc");
        for edge in [-arc, arc] {
            let x = l.x_of(l.center + edge);
            assert!(x > 60.0 && x < SCREEN_W - 60.0, "gun {i}: arc edge at {x}");
        }
        // The default view spans about 6:30 to 11:30 on the port side.
        assert!(l.sees(l.center + angle::rad(70.0)) && !l.sees(l.center + angle::rad(80.0)));
    }
}

#[test]
fn a_ship_forward_of_the_arc_is_seen_but_the_gun_cannot_bear_on_her() {
    // Her crews are taken off, so the only shells are ours.
    let mut world = world_with("target_forward", |t| t.enemy.crews = 0);
    // Train hard toward the bow, then try every elevation.
    hold(&mut world, RIGHT, 600);
    let arc = angle::rad(world.tuning.gunnery.arc_deg);
    assert!((world.own_ship().guns[1].train - arc).abs() < 1e-4);

    let enemy = world.ships[1].pos;
    let l = Lens::of(&world, 1);
    let rel = l.bearing_of(enemy);
    assert!(l.sees(rel), "she is in the view");
    assert!(l.offset(rel).abs() > arc + angle::rad(5.0), "and well outside the arc");
    let list = frame(&world);
    let drawn = sprites(&list, "enemy");
    assert_eq!(drawn.len(), 1);
    assert!(drawn[0].1.x > l.x_of(l.center + arc), "drawn right of the arc's edge");

    for tenths in -40..=120 {
        let mut w = world.clone();
        w.ships[0].guns[1].elevation = angle::rad(tenths as f32 / 10.0);
        let mut events = press(&mut w, A);
        events.extend(hold(&mut w, Input::NONE, 900));
        assert!(!events.iter().any(|e| matches!(e, naval::Event::Hit { ship: 1, .. })), "a hit at {tenths}/10 degrees");
    }
}

#[test]
fn the_range_ladder_steps_down_as_she_draws_off() {
    let t = Tuning::default();
    let mut last = 0;
    for d in (20..4000).step_by(10) {
        let step = ladder_step(d as f32, &t);
        assert!(step >= last, "{d} m: step {step} after {last}");
        last = step;
    }
    assert_eq!(ladder_step(30.0, &t), 0);
    assert_eq!(last, LADDER.len() - 1);
    // Her apparent length is within a ladder step of the truth.
    let kx = SCREEN_W / angle::rad(t.view.width_deg);
    for d in [80.0_f32, 190.0, 450.0, 900.0] {
        let truth = t.ship.hull_length / d * kx;
        let drawn = LADDER[ladder_step(d, &t)];
        let ratio = if truth > drawn { truth / drawn } else { drawn / truth };
        assert!(ratio < 1.25, "{d} m: {drawn} px for {truth}");
    }
}

#[test]
fn up_the_screen_is_up_and_far_is_toward_the_horizon() {
    let l = lens(1);
    assert!(l.bore_y(angle::rad(5.0)) < l.bore_y(0.0), "elevation raises the bore");
    assert!((l.bore_y(0.0) - l.horizon).abs() < 1e-3);
    let near = l.y_of(100.0, 0.0);
    let far = l.y_of(2000.0, 0.0);
    assert!(near > far && far > l.horizon, "the sea's surface rises toward the horizon");
    assert!(l.y_of(500.0, 30.0) < l.horizon, "a masthead stands above it");
}

#[test]
fn the_roll_lifts_the_port_guns_and_drops_the_starboard_ones_together() {
    let t = Tuning::default();
    let heel = angle::rad(2.0); // to starboard
    let (p, s) = (Lens::new(1, Vec2::ZERO, 0.0, heel, &t), Lens::new(4, Vec2::ZERO, 0.0, heel, &t));
    // Port guns point higher: their horizon drops down the screen.
    assert!(p.horizon > lens(1).horizon);
    assert!(s.horizon < lens(4).horizon);
    assert!(gunnery::roll_on(1, heel) > 0.0 && gunnery::roll_on(4, heel) < 0.0);
}
