//! What a step costs. Rollback may step one frame twelve times over, so a step
//! must stay well under a millisecond with every gun's shell in the air.

mod common;

use common::*;
use engine::prelude::*;
use naval::angle;

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the step's wall time is measured and printed, never fed to the game"
)]
fn a_step_with_two_broadsides_in_the_air_costs_well_under_a_millisecond() {
    let mut world = world("port_gun");
    // Every gun of both ships fires, at a spread of elevations.
    for k in 0..2 {
        for (i, gun) in world.ships[k].guns.iter_mut().enumerate() {
            gun.elevation = angle::rad(i as f32);
        }
    }
    let mut events = Vec::new();
    for k in 0..2 {
        for i in 0..12 {
            naval::gunnery::fire(&mut world, k, i, &mut events);
        }
    }
    assert_eq!(world.shells.len(), 24);
    let steps = 600;
    let start = std::time::Instant::now();
    let mut flying = 0;
    for _ in 0..steps {
        world.step(&Input { up: true, ..Input::NONE }, &mut events);
        flying += world.shells.len();
    }
    let per = start.elapsed().as_secs_f64() * 1000.0 / steps as f64;
    println!("sim step: {per:.4} ms with {:.1} shells in the air on average", flying as f64 / steps as f64);
    assert!(per < 0.25, "a step cost {per} ms");
}
