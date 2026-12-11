//! The game as a whole: its assets, every start, what each view draws, and the
//! engine's checks that rollback leans on: the same input plays the same game,
//! a snapshot restores it, and random input never breaks a per-step rule.

mod common;

use std::path::Path;

use common::*;
use engine::assets::check_folder;
use engine::prelude::*;
use naval::scenarios::STARTS;
use naval::{Station, Tuning, World};

#[test]
fn the_assets_folder_is_the_asset_list_and_it_loads() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    if let Err(problems) = check_folder(&folder, World::ASSETS) {
        panic!("assets:\n{problems}");
    }
}

#[test]
fn every_start_builds_two_ships_and_a_sailor_and_keeps_the_rules() {
    for name in STARTS {
        let mut world = world(name);
        assert_eq!(world.ships.len(), 2, "{name}");
        assert_eq!(world.crew.len(), naval::SEATS as usize, "{name}: a sailor a seat");
        let aboard: Vec<u32> = world.crew.iter().filter(|s| s.aboard).map(|s| s.seat).collect();
        assert_eq!(aboard, [0], "{name}: seat 0 alone on deck at frame 0");
        assert_eq!(world.check_invariants(), Ok(()), "{name}");
        hold(&mut world, Input::NONE, 120);
        let frame = render(&world, Overlay::Off);
        assert_eq!((frame.width(), frame.height()), World::CANVAS_SIZE, "{name}");
    }
}

#[test]
fn the_deck_view_draws_the_ship_the_sailor_her_guns_and_the_enemy_or_a_mark() {
    let world = world("open_sea");
    let list = frame(&world);
    for tag in ["sea", "ship", "sailor", "cannon"] {
        assert!(list.tagged(tag).count() > 0, "no `{tag}` drawn");
    }
    // 300 m off is past the screen's edge at 4 px a metre, so she is a mark.
    assert!(list.tagged("mark").count() > 0);
    assert_eq!(sprites(&list, "cannon").len(), 6, "the six guns of the deck she is on");
}

#[test]
fn the_gun_view_draws_the_enemy_on_the_range_ladder() {
    let world = world("port_gun");
    assert_eq!(world.sailor(0).station, Some(Station::Gun(1)));
    let list = frame(&world);
    let enemy = sprites(&list, "enemy");
    assert_eq!(enemy.len(), 1);
    assert!(enemy[0].0.starts_with("enemy_r"), "{}", enemy[0].0);
}

fn run(script: &str) -> Run<World> {
    let script = Script::parse_inline(script).expect("a valid inline script");
    Run::<World>::new(3, Tuning { start: "port_gun".into(), ..Tuning::default() }, script)
}

#[test]
fn the_same_input_plays_the_same_game_and_a_snapshot_restores_it() {
    // Aim, fire, stand down, walk, man the gun again and fire again.
    let run = run("up:40 right:30 a:2 wait:200 b:2 left:60 up:30 right:60 a:2 a:2 wait:600 a:2 wait:400");
    assert!(check_determinism(&run).is_ok());
    assert!(check_restore(&run).is_ok());
}

#[test]
fn random_input_never_breaks_a_rule() {
    for start in ["open_sea", "port_gun", "lower_gun"] {
        let batch = Batch::<World> {
            seed: 7,
            runs: 6,
            frames: 1800,
            moves: false,
            start: BatchStart::Seed { tuning: Tuning { start: start.into(), ..Tuning::default() } },
        };
        let outcome = fuzz(&batch);
        if let Some(failure) = &outcome.failure {
            panic!("{start}, run {}: {}", failure.run, failure.failure);
        }
    }
}
