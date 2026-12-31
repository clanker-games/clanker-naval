//! Co-op: up to four seats share one ship. A seat's sailor comes on deck at its
//! first press and goes below when its player is away; two seats never work one
//! station; each seat draws its own station; and the guns no seat mans are
//! worked by AI crews that lay on the enemy and fire on the captain's order.

mod common;

use common::*;
use engine::prelude::*;
use naval::crew::{HELM, gun_stand, muster_point};
use naval::gunnery::{self, Board};
use naval::gun_crews::{self, Order};
use naval::{Deck, Event, SEATS, Station, Tuning, World};

const AWAY: Input = Input::AWAY;

fn fired_guns(events: &[Event]) -> Vec<u32> {
    let mut guns: Vec<u32> = events
        .iter()
        .filter_map(|e| match e {
            Event::Fired { ship: 0, gun, .. } => Some(*gun),
            _ => None,
        })
        .collect();
    guns.sort_unstable();
    guns.dedup();
    guns
}

fn hits_on_enemy(events: &[Event]) -> usize {
    events.iter().filter(|e| matches!(e, Event::Hit { ship: 1, .. })).count()
}

#[test]
fn a_seat_comes_on_deck_at_its_first_press_and_goes_below_when_away() {
    let mut world = world("open_sea");
    assert_eq!(SEATS, 4);
    // Seats 1 to 3 hold nothing: nobody is there.
    hold_seats(&mut world, &[Input::NONE; 4], 30);
    assert!((1..4).all(|seat| !world.sailor(seat).aboard));
    // Seat 2 presses: her sailor comes up on the weather deck, at her own spot.
    let events = step_seats(&mut world, &[Input::NONE, Input::NONE, RIGHT]);
    assert!(events.contains(&Event::Mustered { seat: 2 }));
    let sailor = world.sailor(2);
    assert!(sailor.aboard);
    assert_eq!((sailor.deck, sailor.pos), (Deck::Upper, muster_point(2)));
    // A seat that is away from frame 0 never comes up.
    hold_seats(&mut world, &[Input::NONE, Input::NONE, Input::NONE, AWAY], 60);
    assert!(!world.sailor(3).aboard);
    // Away: she goes below.
    let events = step_seats(&mut world, &[Input::NONE, Input::NONE, AWAY]);
    assert!(events.contains(&Event::WentBelow { seat: 2 }));
    assert!(!world.sailor(2).aboard);
}

#[test]
fn two_seats_never_work_one_station() {
    // Seat 0 mans the port waist gun.
    let mut world = world("port_gun");
    step_seats(&mut world, &[Input::NONE, RIGHT]);
    walk_seat_to(&mut world, 1, gun_stand(1));
    step_seats(&mut world, &[Input::NONE, A]);
    step_seats(&mut world, &[Input::NONE, Input::NONE]);
    assert_eq!(world.sailor(1).station, None, "the gun is taken");
    // Seat 0 stands down: now seat 1 can man her.
    step_seats(&mut world, &[B]);
    step_seats(&mut world, &[Input::NONE]);
    step_seats(&mut world, &[Input::NONE, A]);
    assert_eq!(world.sailor(1).station, Some(Station::Gun(1)));

    // The helm too.
    let mut world = world_of("helm");
    step_seats(&mut world, &[Input::NONE, RIGHT]);
    walk_seat_to(&mut world, 1, HELM);
    step_seats(&mut world, &[Input::NONE, A]);
    assert_eq!(world.sailor(1).station, None, "the helm is taken");
    assert_eq!(world.sailor(0).station, Some(Station::Helm));
}

fn world_of(start: &str) -> World {
    world(start)
}

#[test]
fn each_seat_draws_its_own_station() {
    let mut world = world("port_gun");
    // Seat 1 comes up; seat 2 comes up and takes the helm.
    step_seats(&mut world, &[Input::NONE, RIGHT, RIGHT]);
    walk_seat_to(&mut world, 2, HELM);
    step_seats(&mut world, &[Input::NONE, Input::NONE, A]);
    assert_eq!(world.sailor(2).station, Some(Station::Helm));

    // Seat 0 looks out along her gun: the gun view, with the enemy on the ladder.
    let gun = frame_of(&world, 0);
    assert!(gun.tagged("gun").count() > 0 && gun.tagged("arc").count() > 0);
    assert_eq!(sprites(&gun, "enemy").len(), 1);
    assert_eq!(gun.tagged("sailor").count(), 0);
    // Seat 1 sees the deck from above, herself and her two mates, and the AI
    // crews at the four guns of the weather deck no seat mans.
    let deck = frame_of(&world, 1);
    assert_eq!(deck.tagged("sailor").count(), 1);
    assert_eq!(sprites(&deck, "mate").len(), 2, "seat 0 at her gun and seat 2 at the helm");
    assert_eq!(sprites(&deck, "gun_crew").len(), 5, "the weather deck's six guns, less seat 0's");
    // Seat 3, below, is shown the weather deck and how to come up.
    let below = frame_of(&world, 3);
    assert!(below.tagged("ship").count() > 0);
    assert_eq!(below.tagged("sailor").count(), 0);
    // The three are three different pictures.
    let names = |list: &DrawList| format!("{:?}", list.tagged("hud").count());
    assert_ne!(names(&gun), names(&deck));
}

#[test]
fn the_gun_crews_hold_their_fire_until_the_captain_orders_it_then_hit_her() {
    // Seat 0 at the helm; the enemy 300 m off the port beam on the same course.
    let mut world = world("helm");
    let events = hold_seats(&mut world, &[Input::NONE], 600);
    assert!(fired_guns(&events).is_empty(), "nobody fires without the order");
    // The port guns are laid on her: trained near the beam and elevated.
    for i in [0, 1, 2, 6, 7, 8] {
        let lay = gun_crews::lay(world.own_ship(), i, &world.ships[1], &world.tuning).unwrap();
        assert!(lay.bears, "gun {i}");
        let gun = &world.own_ship().guns[i as usize];
        let error = angle_deg(gun.error_train).abs() + 0.2;
        assert!((angle_deg(gun.train - lay.train)).abs() <= error, "gun {i} trained {} for {}", gun.train, lay.train);
    }

    // The captain orders fire as she bears.
    let mut events = step_seats(&mut world, &[A]);
    assert!(events.contains(&Event::Ordered { seat: 0, order: Order::FireAsSheBears }));
    assert_eq!(world.own_ship().order, Order::FireAsSheBears);
    events.extend(hold_seats(&mut world, &[Input::NONE], 300));
    // The port battery fires; the starboard guns, which cannot bear, do not.
    let fired = fired_guns(&events);
    assert_eq!(fired, [0, 1, 2, 6, 7, 8], "the port battery fires");
    assert!(hits_on_enemy(&events) >= 3, "{} hits of six at 300 m", hits_on_enemy(&events));

    // Hold fire: once the shells in the air have landed, no gun fires again.
    step_seats(&mut world, &[Input::NONE]);
    let events = step_seats(&mut world, &[A]);
    assert!(events.contains(&Event::Ordered { seat: 0, order: Order::HoldFire }));
    let events = hold_seats(&mut world, &[Input::NONE], 900);
    assert!(fired_guns(&events).is_empty());
}

fn angle_deg(r: f32) -> f32 {
    r.to_degrees()
}

#[test]
fn a_crew_that_lays_without_error_hits_with_every_shot() {
    // At three ranges off the port beam, both ships under way.
    for dist in [250.0, 450.0, 700.0] {
        let mut world = world_with("helm", |t: &mut Tuning| {
            t.crew.error_train_deg = 0.0;
            t.crew.error_elev_deg = 0.0;
        });
        for gun in &mut world.ships[0].guns {
            gun.error_train = 0.0;
            gun.error_elev = 0.0;
        }
        let own = world.ships[0].pos;
        let heading = world.ships[0].heading;
        world.ships[1].pos = own + Vec2::from_angle(heading - std::f32::consts::FRAC_PI_2) * dist;
        world.ships[0].order = Order::FireAsSheBears;
        let mut events = Vec::new();
        // Until each of the six port guns has fired once and her shell landed.
        for _ in 0..600 {
            events.extend(step_seats(&mut world, &[Input::NONE]));
            let fired = events.iter().filter(|e| matches!(e, Event::Fired { ship: 0, .. })).count();
            if fired >= 6 && world.shells.is_empty() {
                break;
            }
        }
        let first: Vec<u32> = events
            .iter()
            .filter_map(|e| match e {
                Event::Fired { ship: 0, shell, .. } => Some(*shell),
                _ => None,
            })
            .take(6)
            .collect();
        assert_eq!(first.len(), 6, "{dist} m: six guns fire");
        let hit = |id: u32| events.iter().any(|e| matches!(e, Event::Hit { shell, ship: 1, .. } if *shell == id));
        assert!(first.iter().all(|&id| hit(id)), "{dist} m: every laid shot hits");
    }
}

#[test]
fn a_gun_a_seat_mans_is_hers_and_the_crew_takes_her_back_when_she_leaves() {
    let mut world = world("port_gun");
    world.ships[0].order = Order::FireAsSheBears;
    // Seat 0 holds her gun level and on the beam and does not fire.
    let train = world.own_ship().guns[1].train;
    let events = hold_seats(&mut world, &[Input::NONE], 300);
    assert!(!fired_guns(&events).contains(&1), "the AI never fires a manned gun");
    assert_eq!(world.own_ship().guns[1].train, train, "nor trains her");
    assert!(fired_guns(&events).contains(&0));
    // Her player goes away: she goes below, and the gun's AI crew takes her.
    let events = step_seats(&mut world, &[AWAY]);
    assert!(events.contains(&Event::LeftStation { seat: 0 }));
    assert!(events.contains(&Event::WentBelow { seat: 0 }));
    assert!(!gun_crews::manned_by_seat(&world, 1));
    let events = hold_seats(&mut world, &[AWAY], 600);
    assert!(fired_guns(&events).contains(&1));
}

#[test]
fn a_helmsman_who_goes_away_leaves_the_rudder_amidships() {
    let mut world = world("helm");
    hold_seats(&mut world, &[RIGHT], 30);
    assert_eq!(world.own_ship().rudder, 1.0);
    step_seats(&mut world, &[AWAY]);
    assert_eq!(world.own_ship().rudder, 0.0);
    assert_eq!(world.sailor(0).station, None);
    assert!(!world.sailor(0).aboard);
}

#[test]
fn the_starboard_battery_answers_a_ship_to_starboard() {
    let mut world = world("starboard_gun");
    world.ships[0].order = Order::FireAsSheBears;
    let events = hold_seats(&mut world, &[Input::NONE], 400);
    // Seat 0 mans starboard gun 4; the other five starboard guns fire.
    let fired = fired_guns(&events);
    assert_eq!(fired, [3, 5, 9, 10, 11]);
    assert!(fired.iter().all(|&i| gunnery::mount(i).board == Board::Starboard));
}

#[test]
fn a_seat_s_time_played_is_its_time_on_deck() {
    let mut world = world("open_sea");
    hold_seats(&mut world, &[Input::NONE; 4], 30);
    // Seat 0 has the deck from the start; the others wait for a press.
    assert_eq!([0, 1, 2, 3].map(|seat| world.in_play(seat)), [true, false, false, false]);
    step_seats(&mut world, &[Input::NONE, Input::NONE, RIGHT]);
    hold_seats(&mut world, &[Input::NONE; 4], 30);
    assert_eq!([0, 1, 2, 3].map(|seat| world.in_play(seat)), [true, false, true, false]);
    // Away she goes below, and she plays on once a press brings her back.
    hold_seats(&mut world, &[Input::NONE, Input::NONE, AWAY], 30);
    assert!(!world.in_play(2) && world.in_play(0));
    step_seats(&mut world, &[Input::NONE, Input::NONE, UP]);
    assert!(world.in_play(2));
}

fn four_seat_run(script: &str) -> Run<World> {
    let script = Script::parse_inline(script).expect("a valid inline script");
    Run::<World>::new(5, Tuning { start: "helm".into(), ..Tuning::default() }, script)
}

#[test]
fn four_seats_play_the_same_game_from_the_same_input_and_a_snapshot_restores_it() {
    // The captain orders fire and steers; seat 1 walks to a gun on the gun
    // deck; seat 2 walks about and goes away; seat 3 never comes.
    let run = four_seat_run(
        "a:2 wait:60 left:90 wait:400 a:2 wait:200 \
         | right:4 wait:10 right:120 down:40 up:80 a:2 wait:300 \
         | up:20 left:60 wait:100 away:400 \
         | away:900",
    );
    assert!(check_determinism(&run).is_ok());
    assert!(check_restore(&run).is_ok());
}
