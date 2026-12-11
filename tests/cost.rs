//! What a step costs. Rollback may step one frame twelve times over, so a step
//! must stay well under a millisecond with every gun's shell in the air, four
//! seats aboard and the AI gun crews laying and firing. Grape is the worst
//! case: every gun's bag of balls in the air at once.

mod common;

use common::*;
use engine::prelude::*;
use naval::angle;

#[test]
#[expect(
    clippy::disallowed_types,
    reason = "the step's wall time is measured and printed, never fed to the game"
)]
fn a_step_with_two_broadsides_of_grape_in_the_air_costs_well_under_a_millisecond() {
    let mut world = world("port_gun");
    // Every AI crew on the order to fire, and three more seats on deck.
    world.ships[0].order = naval::Order::FireAsSheBears;
    step_seats(&mut world, &[Input::NONE, RIGHT, UP, LEFT]);
    // Every gun of both ships fires grape, at a spread of elevations.
    for k in 0..2 {
        for (i, gun) in world.ships[k].guns.iter_mut().enumerate() {
            gun.elevation = angle::rad(i as f32);
            gun.shot = naval::Shot::Grape;
        }
    }
    let mut events = Vec::new();
    for k in 0..2 {
        for i in 0..12 {
            naval::gunnery::fire(&mut world, k, i, &mut events);
        }
    }
    assert_eq!(world.shells.len(), 24 * world.tuning.gunnery.grape_balls as usize);
    let steps = 600;
    let start = std::time::Instant::now();
    let mut flying = 0;
    for _ in 0..steps {
        world.step_players(&[UP, RIGHT, UP, LEFT], &mut events);
        flying += world.shells.len();
    }
    let per = start.elapsed().as_secs_f64() * 1000.0 / steps as f64;
    println!("sim step: {per:.4} ms with {:.1} shells in the air on average", flying as f64 / steps as f64);
    assert!(per < 0.25, "a step cost {per} ms");
}
