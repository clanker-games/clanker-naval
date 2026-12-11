//! The crew: walking the deck, the ladder between decks, the helm, and manning
//! a gun, which switches the view.

mod common;

use common::*;
use naval::crew::{HELM, LADDER, gun_stand};
use naval::{Deck, Station};

#[test]
fn a_sailor_walks_to_a_gun_mans_it_and_sees_out_along_her_beam() {
    let mut world = world("open_sea");
    assert!(sprites(&frame(&world), "enemy").is_empty() || frame(&world).tagged("mark").count() > 0);
    walk_to(&mut world, gun_stand(1));
    press(&mut world, A);
    assert_eq!(world.sailor(0).station, Some(Station::Gun(1)));
    let list = frame(&world);
    let enemy = sprites(&list, "enemy");
    assert_eq!(enemy.len(), 1, "the gun view shows her");
    assert!(enemy[0].0.starts_with("enemy_r"));
    press(&mut world, B);
    assert_eq!(world.sailor(0).station, None);
    assert!(frame(&world).tagged("sailor").count() > 0, "back on deck");
}

#[test]
fn the_ladder_takes_her_down_to_the_lower_battery() {
    let mut world = world("open_sea");
    walk_to(&mut world, LADDER);
    press(&mut world, A);
    assert_eq!(world.sailor(0).deck, Deck::Lower);
    assert!(sprites(&frame(&world), "ship").iter().any(|s| s.0 == "ship_top_gundeck"));
    walk_to(&mut world, gun_stand(7));
    press(&mut world, A);
    assert_eq!(world.sailor(0).station, Some(Station::Gun(7)));
    press(&mut world, B);
    walk_to(&mut world, LADDER);
    press(&mut world, A);
    assert_eq!(world.sailor(0).deck, Deck::Upper);
}

#[test]
fn the_helm_sets_sail_and_turns_her() {
    let mut world = world("open_sea");
    walk_to(&mut world, HELM);
    press(&mut world, A);
    assert_eq!(world.sailor(0).station, Some(Station::Helm));
    press(&mut world, UP);
    assert_eq!(world.own_ship().sail, 2);
    let before = world.own_ship().heading;
    hold(&mut world, RIGHT, 240);
    let turned = naval::angle::wrap(world.own_ship().heading - before);
    assert!(turned > 0.2, "hard to starboard for 4 s turned her {turned} rad");
    press(&mut world, B);
    assert_eq!(world.sailor(0).station, None);
    assert_eq!(world.own_ship().rudder, 0.0);
}

#[test]
fn she_cannot_walk_off_the_deck() {
    let mut world = world("open_sea");
    hold(&mut world, UP, 400);
    hold(&mut world, RIGHT, 900);
    hold(&mut world, DOWN, 900);
    hold(&mut world, LEFT, 2000);
    let p = world.sailor(0).pos;
    assert!(p.x >= naval::crew::WALK_AFT - 1e-3 && p.y.abs() <= naval::crew::walk_half_width(p.x) + 1e-3);
}
