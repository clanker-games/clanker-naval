//! Sailing: the wind drives her by its angle, a beam reach fastest and head to
//! wind not at all; the computer's captain keeps his distance.

mod common;

use common::*;
use engine::prelude::*;
use naval::angle;
use naval::sailing::{off_wind, target_speed};

fn speed_on(compass: f32) -> f32 {
    // Her guns quiet, so no shot slows us.
    let mut world = world_with("open_sea", |t| t.enemy.crews = 0);
    world.ships[0].heading = angle::from_compass(compass);
    hold(&mut world, Input::NONE, 60 * 60);
    world.own_ship().speed
}

#[test]
fn head_to_wind_she_stops_and_on_a_beam_reach_she_is_fastest() {
    // The wind is from the north.
    let irons = speed_on(0.0);
    let close = speed_on(60.0);
    let beam = speed_on(90.0);
    let running = speed_on(180.0);
    assert!(irons < 0.1, "in irons {irons}");
    assert!(beam > close && beam > running, "close {close}, beam {beam}, running {running}");
}

#[test]
fn more_sail_more_speed_and_the_wind_s_angle_is_read_both_ways() {
    let mut world = world("open_sea");
    let t = world.tuning.clone();
    let mut ship = world.ships[0].clone();
    let battle = target_speed(&ship, &t);
    ship.sail = 2;
    assert!(target_speed(&ship, &t) > battle);
    ship.sail = 0;
    assert_eq!(target_speed(&ship, &t), 0.0);
    for c in [30.0_f32, 100.0, 170.0] {
        let a = off_wind(angle::from_compass(c), &t);
        let b = off_wind(angle::from_compass(360.0 - c), &t);
        assert!((a - b).abs() < 1e-4);
    }
    hold(&mut world, Input::NONE, 10);
}

#[test]
fn the_enemy_keeps_her_distance_and_out_of_irons() {
    let mut world = world("open_sea");
    let (near, far) = (world.tuning.enemy.near, world.tuning.enemy.far);
    for minute in 0..10 {
        hold(&mut world, Input::NONE, 3600);
        let d = world.ships[1].pos.distance(world.own_ship().pos);
        assert!(d > near * 0.5 && d < far * 1.5, "minute {minute}: {d} m");
        assert!(off_wind(world.ships[1].heading, &world.tuning) > angle::rad(40.0));
    }
}
