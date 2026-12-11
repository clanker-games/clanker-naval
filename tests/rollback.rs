//! The battle under rollback (A128 of the engine), with no window and no
//! network: two and four clients over the engine's packet link in memory, late
//! and lossy by a seed. Each player's input changes nearly every frame, so most
//! guesses of the others' input are wrong and frames are stepped again as deep
//! as the link is late. Every client must settle on the world `sim` gives for
//! the inputs they held, with no desync.
//!
//! `cargo test --release --test rollback -- --nocapture` prints what a match
//! cost: the frames stepped again, the deepest, and the longest time one
//! display frame's steps took.

// The one place a clock is read: what the steps cost is the question here.
// The game itself reads none.
#![allow(clippy::disallowed_types)]

use std::time::{Duration, Instant};

use engine::prelude::*;
use net::{DirectRelay, MemoryPackets, PacketHub, Rollback, RollbackLink};
use naval::{Event, SEATS, Tuning, World};

/// The window the shipped player plays a rollback match with.
const WINDOW: u32 = 12;

/// A number from a seat and a frame, the same on every run.
fn mix(seat: u32, frame: u64) -> u64 {
    let mut x = frame.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ u64::from(seat).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 31;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 29)
}

/// What player `seat` holds at frame `frame`. Seat 0 is the captain at the
/// helm: she steers one way and the other and gives the order to fire and to
/// hold in turn. The others come on deck, walk the decks a leg at a time, and
/// press `a` and `b` now and then, so they man guns, lay them, fire, stand down
/// and take the ladder. A button changes every few frames.
fn held(seat: u32, frame: u64) -> Input {
    let r = mix(seat, frame / 3);
    if seat == 0 {
        return Input {
            left: (frame / 200).is_multiple_of(2) && !r.is_multiple_of(3),
            right: !(frame / 200).is_multiple_of(2) && !r.is_multiple_of(3),
            a: frame % 300 < 2 && frame > 30,
            ..Input::NONE
        };
    }
    let leg = (frame / 40 + u64::from(seat)) % 4;
    Input {
        right: leg == 0 || r % 7 == 1,
        down: leg == 1 && r.is_multiple_of(2),
        left: leg == 2,
        up: leg == 3 || r % 7 == 2,
        a: r.is_multiple_of(11),
        b: r.is_multiple_of(29),
        ..Input::NONE
    }
}

struct Client {
    seat: u32,
    link: RollbackLink<World, DirectRelay<MemoryPackets>>,
    settled: Vec<Vec<Input>>,
    events: Vec<Event>,
    stalls: u64,
    again: u64,
    deepest: u64,
    longest: Duration,
    total: Duration,
    ticks: u64,
}

impl Client {
    fn new(hub: &PacketHub, seat: u32, players: u32, tuning: &Tuning) -> Client {
        let relay = DirectRelay::new(SEATS, seat, 7, hub.packets(seat));
        let mut rollback = Rollback::new(SEATS, seat, 0, WINDOW);
        // A match of fewer players than seats: the rest are no one's.
        for other in players..SEATS {
            rollback.unseated(other);
        }
        Client {
            seat,
            link: RollbackLink::new(rollback, relay, World::new(1, tuning.clone())),
            settled: Vec::new(),
            events: Vec::new(),
            stalls: 0,
            again: 0,
            deepest: 0,
            longest: Duration::ZERO,
            total: Duration::ZERO,
            ticks: 0,
        }
    }

    fn done(&self, end: u64) -> bool {
        self.link.frame() >= end && self.settled.len() as u64 >= end
    }

    /// One display frame, as the player's window does it.
    fn tick(&mut self, end: u64) {
        let began = Instant::now();
        let again = self.link.poll(&mut self.events, &mut self.settled).unwrap();
        self.again += again;
        self.deepest = self.deepest.max(again);
        if self.link.frame() < end {
            let local = held(self.seat, self.link.frame());
            let stepped = self.link.step(local, &mut self.events, &mut self.settled);
            if !stepped && !self.link.rollback().ready() {
                self.stalls += 1;
            }
        }
        let took = began.elapsed();
        self.longest = self.longest.max(took);
        self.total += took;
        self.ticks += 1;
    }
}

/// The world `sim` gives for a match's settled inputs.
fn sim(settled: &[Vec<Input>], tuning: &Tuning) -> World {
    let mut script = Script::new();
    for inputs in settled {
        script.add(inputs, 1);
    }
    let run = Run::<World>::new(1, tuning.clone(), script);
    let mut runner = run.runner();
    runner.run_to(run.end());
    runner.state().clone()
}

/// A match of `players` clients for `end` frames over a link whose packets take
/// `latency` ticks and of which `loss` in a thousand are lost.
fn played(players: u32, end: u64, latency: (u64, u64), loss: u32) -> Vec<Client> {
    let tuning = Tuning { start: "helm".into(), ..Tuning::default() };
    let hub = PacketHub::new(SEATS, 11, latency, loss);
    let mut clients: Vec<Client> = (0..players).map(|seat| Client::new(&hub, seat, players, &tuning)).collect();
    for _ in 0..end * 4 {
        if clients.iter().all(|client| client.done(end)) {
            break;
        }
        hub.tick();
        for client in &mut clients {
            client.tick(end);
        }
    }
    assert!(clients.iter().all(|client| client.done(end)), "the match did not end");
    let first = &clients[0].settled;
    assert!(clients.iter().all(|client| client.settled == *first), "the clients settled different inputs");
    let state = sim(first, &tuning);
    for client in &clients {
        assert_eq!(client.link.rollback().desync(), None, "player {}", client.seat + 1);
        assert_eq!(client.link.rollback().settled(), end);
        assert!(*client.link.state() == state, "player {} did not end on the world sim gives", client.seat + 1);
    }
    // The seats no one played stayed below; the played ones came on deck.
    for seat in 0..SEATS {
        assert_eq!(state.sailor(seat).aboard, seat < players, "seat {seat}");
    }
    clients
}

fn report(name: &str, clients: &[Client]) {
    for client in clients {
        println!(
            "{name} player {}: again {:.1} a frame, deepest {}, waited {}, mean {:.3} ms, longest {:.3} ms",
            client.seat + 1,
            client.again as f64 / client.ticks as f64,
            client.deepest,
            client.stalls,
            client.total.as_secs_f64() * 1000.0 / client.ticks as f64,
            client.longest.as_secs_f64() * 1000.0,
        );
    }
}

fn check(name: &str, clients: &[Client]) {
    report(name, clients);
    let world = clients[0].link.state();
    // The battle was fought: the gun crews fired on the captain's order.
    let fired = clients[0].events.iter().filter(|e| matches!(e, Event::Fired { .. })).count();
    assert!(fired >= 6, "{fired} shots fired");
    assert!(world.ships[1].hits > 0, "no hit on the enemy");
    for client in clients {
        assert!(client.again > 300, "player {} stepped again {} frames", client.seat + 1, client.again);
        assert!(client.deepest <= u64::from(WINDOW));
    }
}

#[test]
fn two_players_who_guess_wrong_end_on_the_world_sim_gives() {
    // Two to six frames late, 33 to 100 ms, and a tenth of the packets lost.
    let clients = played(2, 1800, (2, 6), 100);
    check("2 players", &clients);
}

#[test]
fn four_players_who_guess_wrong_end_on_the_world_sim_gives() {
    let clients = played(4, 1800, (2, 6), 100);
    check("4 players", &clients);
}

#[test]
fn four_players_on_a_bad_link_still_end_on_the_world_sim_gives() {
    // Up to the whole window late, 200 ms, and a quarter of the packets lost.
    let clients = played(4, 900, (4, 12), 250);
    report("4 players, bad link", &clients);
}
