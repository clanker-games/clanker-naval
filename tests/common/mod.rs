//! What the tests share: a world from a start, a step with its per-step checks,
//! walking a sailor to a place, and where a tagged sprite was drawn.

#![allow(dead_code)]

use engine::prelude::*;
use naval::{Event, Tuning, World};

/// The world of a start, seed 1.
pub fn world(start: &str) -> World {
    world_with(start, |_| {})
}

/// The same with the tuning changed first.
pub fn world_with(start: &str, change: impl FnOnce(&mut Tuning)) -> World {
    let mut tuning = Tuning { start: start.to_string(), ..Tuning::default() };
    change(&mut tuning);
    World::new(1, tuning)
}

/// One step, its events, and the per-step checks.
pub fn step(world: &mut World, input: Input) -> Vec<Event> {
    let mut events = Vec::new();
    world.step(&input, &mut events);
    if let Err(problem) = world.check_invariants() {
        panic!("step {}: {problem}", world.tick);
    }
    events
}

/// `n` steps of the same input, and every event.
pub fn hold(world: &mut World, input: Input, n: u32) -> Vec<Event> {
    let mut all = Vec::new();
    for _ in 0..n {
        all.extend(step(world, input));
    }
    all
}

/// A press: one step down, one step up.
pub fn press(world: &mut World, input: Input) -> Vec<Event> {
    let mut events = step(world, input);
    events.extend(step(world, Input::NONE));
    events
}

pub const A: Input = Input { a: true, ..Input::NONE };
pub const B: Input = Input { b: true, ..Input::NONE };
pub const UP: Input = Input { up: true, ..Input::NONE };
pub const DOWN: Input = Input { down: true, ..Input::NONE };
pub const LEFT: Input = Input { left: true, ..Input::NONE };
pub const RIGHT: Input = Input { right: true, ..Input::NONE };

/// Walks seat 0's sailor to `to` on her deck, as a player would with the
/// arrows: right is forward, up is to port. Panics if she cannot get there.
pub fn walk_to(world: &mut World, to: Vec2) {
    for _ in 0..2000 {
        let at = world.sailor(0).pos;
        let gap = to - at;
        if gap.length() < 0.3 {
            return;
        }
        let input = Input {
            right: gap.x > 0.15,
            left: gap.x < -0.15,
            down: gap.y > 0.15,
            up: gap.y < -0.15,
            ..Input::NONE
        };
        step(world, input);
    }
    panic!("the sailor stuck at {:?} on her way to {to:?}", world.sailor(0).pos);
}

/// Where each sprite tagged `kind` was drawn: its name, origin and mirror.
pub fn sprites(list: &DrawList, kind: &str) -> Vec<(&'static str, Vec2, bool)> {
    list.tagged(kind)
        .filter_map(|command| match command.op {
            Op::Sprite { name, pos, flip_x, .. } => Some((name, pos, flip_x)),
            _ => None,
        })
        .collect()
}

/// What seat 0 sees this step.
pub fn frame(world: &World) -> DrawList {
    let mut list = DrawList::new();
    world.draw(&mut list);
    list
}

/// One step with an input for each seat, the seats past the list holding
/// nothing, and the per-step checks.
pub fn step_seats(world: &mut World, inputs: &[Input]) -> Vec<Event> {
    let mut all = vec![Input::NONE; naval::SEATS as usize];
    all[..inputs.len()].copy_from_slice(inputs);
    let mut events = Vec::new();
    world.step_players(&all, &mut events);
    if let Err(problem) = world.check_invariants() {
        panic!("step {}: {problem}", world.tick);
    }
    events
}

/// `n` steps of the same inputs, and every event.
pub fn hold_seats(world: &mut World, inputs: &[Input], n: u32) -> Vec<Event> {
    let mut all = Vec::new();
    for _ in 0..n {
        all.extend(step_seats(world, inputs));
    }
    all
}

/// Walks seat `seat`'s sailor to `to`, the other seats holding nothing.
pub fn walk_seat_to(world: &mut World, seat: u32, to: Vec2) {
    for _ in 0..2000 {
        let at = world.sailor(seat).pos;
        let gap = to - at;
        if gap.length() < 0.3 {
            return;
        }
        let input = Input {
            right: gap.x > 0.15,
            left: gap.x < -0.15,
            down: gap.y > 0.15,
            up: gap.y < -0.15,
            ..Input::NONE
        };
        let mut inputs = vec![Input::NONE; seat as usize + 1];
        inputs[seat as usize] = input;
        step_seats(world, &inputs);
    }
    panic!("seat {seat}'s sailor stuck at {:?} on her way to {to:?}", world.sailor(seat).pos);
}

/// What seat `seat` sees this step.
pub fn frame_of(world: &World, seat: u32) -> DrawList {
    let mut list = DrawList::new();
    world.draw_seat(seat, &mut list);
    list
}
