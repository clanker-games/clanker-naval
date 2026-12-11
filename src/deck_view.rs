//! The deck view: the crew's ship from above, bow to the right, held still
//! while the sea moves past her. A sailor walks the deck she stands on, the
//! weather deck or the gun deck under it.

use engine::prelude::*;

use crate::angle::{self, PI};
use crate::crew::{self, Deck, PX_PER_M, Reach, Station};
use crate::gun_crews::{self, Order};
use crate::gunnery::{self, Board, EffectKind, GUNS, GunCrew};
use crate::sailing::Ship;
use crate::hud::{self, FOAM, RED, SAIL, SEA, YELLOW};
use crate::sailing::{self, Side};
use crate::space;
use crate::{SCREEN_H, SCREEN_W, World};

/// Where the ship's middle sits on the screen.
pub const CENTER: Vec2 = vec2(320.0, 186.0);

/// A point of the crew ship's frame, metres, on the screen.
pub fn to_screen(local: Vec2) -> Vec2 {
    CENTER + local * PX_PER_M
}

pub fn draw(world: &World, seat: u32, d: &mut DrawList) {
    let own = world.own_ship();
    let sailor = world.sailor(seat);
    let tick = world.tick;
    d.clear(SEA[4]);

    // The sea, moving aft as she runs.
    let ox = -((own.log * PX_PER_M) % 32.0);
    for ty in 0..13 {
        for tx in 0..22 {
            let p = vec2(ox + tx as f32 * 32.0, ty as f32 * 32.0 - 16.0);
            d.sprite("sea_top", p).frame(((tx + ty * 3) % 4) as u32).tag("sea", 0);
        }
    }

    // Splashes and hits that fall in sight.
    for e in &world.effects {
        let p = to_screen(space::to_local(e.pos.flat(), own.pos, own.heading));
        if !on_screen(p, 40.0) {
            continue;
        }
        let age = e.age(tick);
        match e.kind {
            EffectKind::Splash => {
                d.sprite("splash_mid", p).frame((age / 6).min(5) as u32).tag("splash", e.id);
            }
            EffectKind::Hit if age < 9 => {
                d.sprite("burst_mid", p).frame((age / 3) as u32).tag("hit", e.id);
            }
            EffectKind::Muzzle if age < 30 => {
                d.sprite("smoke_mid", p).frame((age / 6).min(4) as u32).tag("smoke", e.id);
            }
            EffectKind::Spatter => {
                d.sprite("splash_far", p).frame((age / 4).min(5) as u32).tag("splash", e.id);
            }
            EffectKind::Grape | EffectKind::Rigging if age < 9 => {
                d.sprite("burst_mid", p).frame((age / 3) as u32).tag("hit", e.id);
            }
            _ => {}
        }
    }

    // Other ships: as they lie if near, or a mark at the edge toward them.
    for ship in world.ships.iter().filter(|s| s.id != own.id) {
        let local = space::to_local(ship.pos, own.pos, own.heading);
        let p = to_screen(local);
        let turn = angle::wrap(ship.heading - own.heading);
        if on_screen(p, 120.0) {
            draw_wake(d, p, turn, ship.speed);
            d.sprite("ship_top_deck", p).rotate(turn).tag("enemy", ship.id);
            draw_scars(d, ship, |local| to_screen(space::to_local(space::to_world(local, ship.pos, ship.heading), own.pos, own.heading)));
            if ship.sail > 0 {
                d.sprite("ship_top_sails", p).rotate(turn).tag("enemy", ship.id);
            }
        } else {
            edge_mark(d, p, ship.id, ship.side, world.tuning.view.ladder_scale);
        }
        d.debug().text(vec2(8.0, 120.0), format!("ENEMY {:.0} M", local.length()), FOAM);
    }

    // Our ship, the deck the sailor is on, her guns trained as they lie. A
    // seat with no sailor aboard looks at the weather deck.
    let deck = if sailor.aboard { sailor.deck } else { Deck::Upper };
    draw_wake(d, CENTER, 0.0, own.speed);
    let (deck_sprite, gun_frame) = match deck {
        Deck::Upper => ("ship_top_deck", 0),
        Deck::Lower => ("ship_top_gundeck", 2),
    };
    d.sprite(deck_sprite, CENTER).tag("ship", own.id);
    draw_scars(d, own, to_screen);
    for i in 0..GUNS {
        let m = gunnery::mount(i);
        if m.deck != deck {
            continue;
        }
        let x = gunnery::SLOT_X[m.slot as usize] * PX_PER_M;
        let p = CENTER + vec2(x, m.board.sign() * 14.0);
        let gun = &own.guns[i as usize];
        let frame = if gun.reload > 0 { 1 } else { gun_frame };
        d.sprite("cannon_top", p).frame(frame).rotate(gunnery::bearing(i, gun)).tag("cannon", i);
        // The AI crew at every gun no seat mans, facing out over her; a crew
        // crossing from the other side, on her centreline.
        if !gun_crews::manned_by_seat(world, i) {
            let facing = m.board.beam();
            match gun.crew {
                GunCrew::Manned => {
                    d.sprite("crew_top", to_screen(crew::gun_stand(i))).frame(0).rotate(facing).tag("gun_crew", i);
                }
                GunCrew::Coming(_) => {
                    let at = vec2(crew::gun_stand(i).x, 0.0);
                    let stride = (tick / 8 % 4) as u32;
                    d.sprite("crew_top", to_screen(at)).frame(stride).rotate(facing).tag("gun_crew", i);
                }
                GunCrew::None => {}
            }
        }
    }

    // The crew of every seat on this deck: this seat's own sailor, and her mates
    // with their seat's number over them.
    for mate in world.crew.iter().filter(|m| m.aboard && m.deck == deck) {
        let (pos, facing) = match mate.station {
            Some(Station::Helm) => (crew::HELM, 0.0),
            Some(Station::Gun(i)) => (crew::gun_stand(i), gunnery::mount(i).board.beam()),
            None => (mate.pos, mate.facing),
        };
        let frame = if mate.stride == 0 { 0 } else { mate.stride / 8 % 4 };
        let p = to_screen(pos);
        if mate.seat == seat {
            d.sprite("crew_top", p).frame(frame).rotate(facing).tag("sailor", seat);
        } else {
            d.sprite("crew_top", p).frame(frame).rotate(facing).tag("mate", mate.seat);
            hud::text(d, p + vec2(-7.0, -16.0), format!("P{}", mate.seat + 1), SAIL[2]);
        }
    }
    let at_helm = sailor.aboard && sailor.station == Some(Station::Helm);
    if at_helm && own.sail > 0 {
        d.sprite("ship_top_sails", CENTER).tag("ship", own.id);
    }

    // Shells in flight overhead.
    for shell in &world.shells {
        let p = to_screen(space::to_local(shell.pos.flat(), own.pos, own.heading));
        if on_screen(p, 4.0) {
            d.sprite("shot_round_far", p).tag("shell", shell.id);
        }
    }

    deck_hud(world, seat, d);
}

/// A ship's shot holes along her sides, each at a point of her frame that
/// `place` puts on the screen.
fn draw_scars(d: &mut DrawList, ship: &Ship, place: impl Fn(Vec2) -> Vec2) {
    for (k, scar) in ship.scars.iter().enumerate() {
        let half = crew::hull_half_width(scar.along) - 0.5;
        let p = place(vec2(scar.along, scar.side * half));
        d.sprite("scar_top", p).frame((k % 2) as u32).tag("scar", ship.id);
    }
}

/// Whether a point is on the screen, give or take `margin` pixels.
fn on_screen(p: Vec2, margin: f32) -> bool {
    p.x > -margin && p.x < SCREEN_W + margin && p.y > -margin && p.y < SCREEN_H + margin
}

/// The wake, its point at the bow, longer and whiter with speed.
fn draw_wake(d: &mut DrawList, middle: Vec2, turn: f32, speed: f32) {
    if speed < 1.0 {
        return;
    }
    let frame = if speed < 3.0 { 0 } else if speed < 4.5 { 1 } else { 2 };
    let bow = middle + space::rotate(vec2(98.0, 0.0), turn);
    d.sprite("wake_top", bow).frame(frame).rotate(turn).tag("wake", 0);
}

/// A flag at the edge of the screen, toward a ship out of sight.
fn edge_mark(d: &mut DrawList, p: Vec2, id: u32, side: Side, _scale: f32) {
    let dir = (p - CENTER).normalized();
    // Walk out from the middle to the frame inset 18 pixels.
    let (hx, hy) = (SCREEN_W / 2.0 - 18.0, SCREEN_H / 2.0 - 30.0);
    let t = (hx / dir.x.abs().max(1e-6)).min(hy / dir.y.abs().max(1e-6));
    let at = CENTER + dir * t;
    let color = if side == Side::Theirs { RED[2] } else { FOAM };
    let tip = at + dir * 10.0;
    let side_v = dir.perpendicular() * 5.0;
    d.triangle(tip, at + side_v, at - side_v, color).tag("mark", id);
    d.sprite("flag_enemy", at - dir * 12.0 - vec2(6.0, 4.0)).frame(1).tag("mark", id);
}

fn deck_hud(world: &World, seat: u32, d: &mut DrawList) {
    let own = world.own_ship();
    let t = &world.tuning;
    let sailor = world.sailor(seat);
    let course = angle::to_compass(own.heading);
    let knots = own.speed * 1.944;
    let sails = ["FURLED", "BATTLE SAILS", "FULL SAIL"][usize::from(own.sail.min(2))];
    let off = angle::deg(sailing::off_wind(own.heading, t));
    let point = if off < 45.0 {
        "IN IRONS"
    } else if off < 70.0 {
        "CLOSE HAULED"
    } else if off < 112.0 {
        "BEAM REACH"
    } else if off < 157.0 {
        "BROAD REACH"
    } else {
        "RUNNING"
    };
    hud::panel(d, Rect::new(6.0, 6.0, 252.0, 68.0));
    hud::text(d, vec2(12.0, 10.0), format!("COURSE {} {}  {knots:.1} KN", hud::bearing3(course), hud::point8(course)), FOAM);
    hud::text(d, vec2(12.0, 22.0), format!("{sails}, {point}"), FOAM);
    hud::text(
        d,
        vec2(12.0, 34.0),
        format!("WIND FROM {} {:.0} KN", hud::point8(t.sea.wind_from), t.sea.wind_speed * 1.944),
        FOAM,
    );
    let order = own.order;
    let order_color = if order == Order::FireAsSheBears { YELLOW } else { SAIL[1] };
    hud::text(d, vec2(12.0, 46.0), format!("GUNS: {}, {}", order.name(), own.shot.name()), order_color);
    let damaged = own.hits > 0 || own.rigging > 0 || own.crews < t.ship.crews;
    let color = if damaged { RED[2] } else { FOAM };
    hud::text(
        d,
        vec2(12.0, 58.0),
        format!("HULL {}/{}  RIG {:.0}%  CREWS {}", own.hits, t.ship.hits_to_strike, own.sail_power(t) * 100.0, own.crews),
        color,
    );
    let deck = match sailor.deck {
        Deck::Upper => "WEATHER DECK",
        Deck::Lower => "GUN DECK",
    };
    hud::text(d, vec2(SCREEN_W - 8.0 - deck.len() as f32 * 8.0, SCREEN_H - 14.0), deck, SAIL[2]);
    compass(world, d);
    roster(world, seat, d);
    if let Some(enemy) = world.ships.iter().find(|s| s.side == Side::Theirs) {
        if own.struck {
            hud::big(d, SCREEN_W / 2.0, 60.0, "WE STRIKE OUR COLOURS", RED[2]);
        } else if enemy.struck {
            hud::big(d, SCREEN_W / 2.0, 60.0, "SHE STRIKES HER COLOURS", YELLOW);
        } else if enemy.hits > 0 {
            hud::text(d, vec2(272.0, 10.0), format!("HITS {}/{}", enemy.hits, t.ship.hits_to_strike), FOAM);
        }
    }

    // What the sailor can do here.
    let taken = crew::taken_by_others(world, seat);
    let hint = match sailor.station {
        _ if !sailor.aboard => "PRESS ANY BUTTON TO COME ON DECK".to_string(),
        Some(Station::Helm) => {
            let next = own.order.toggled().name();
            let shot = own.shot.next().name();
            format!("ARROWS STEER AND SAIL  A {next}  START {shot}  B LEAVE")
        }
        _ => match crew::in_reach(sailor.deck, sailor.pos, t.deck.reach, &taken) {
            Some(Reach::Helm) => "A TAKE THE HELM".to_string(),
            Some(Reach::Ladder) => match sailor.deck {
                Deck::Upper => "A DOWN TO THE GUN DECK".to_string(),
                Deck::Lower => "A UP TO THE WEATHER DECK".to_string(),
            },
            Some(Reach::Gun(i)) => {
                let m = gunnery::mount(i);
                let side = if m.board == Board::Port { "PORT" } else { "STARBOARD" };
                format!("A MAN THE {side} {} GUN", ["AFT", "WAIST", "FORE"][m.slot as usize])
            }
            None => "ARROWS WALK".to_string(),
        },
    };
    hud::text(d, vec2(8.0, SCREEN_H - 14.0), hint, YELLOW);
}

/// Where each seat's sailor is, under the compass, so a crew can call to each
/// other: the helm, a gun, a deck, or below.
fn roster(world: &World, seat: u32, d: &mut DrawList) {
    let aboard: Vec<_> = world.crew.iter().filter(|m| m.aboard).collect();
    if aboard.len() < 2 && aboard.iter().all(|m| m.seat == seat) {
        return;
    }
    let x = SCREEN_W - 150.0;
    hud::panel(d, Rect::new(x - 6.0, 76.0, 150.0, 6.0 + 12.0 * aboard.len() as f32));
    for (row, mate) in aboard.iter().enumerate() {
        let place = match mate.station {
            Some(Station::Helm) => "HELM".to_string(),
            Some(Station::Gun(i)) => {
                let m = gunnery::mount(i);
                let deck = if m.deck == Deck::Upper { "UP" } else { "LOW" };
                let side = if m.board == Board::Port { "PORT" } else { "STBD" };
                format!("{deck} {side} {} GUN", ["AFT", "WST", "FWD"][m.slot as usize])
            }
            None if mate.deck == Deck::Upper => "WEATHER DECK".to_string(),
            None => "GUN DECK".to_string(),
        };
        let color = if mate.seat == seat { YELLOW } else { FOAM };
        hud::text(d, vec2(x, 80.0 + 12.0 * row as f32), format!("P{} {place}", mate.seat + 1), color);
    }
}

/// North and the wind, as they lie from the ship, top right.
fn compass(world: &World, d: &mut DrawList) {
    let own = world.own_ship();
    let c = vec2(SCREEN_W - 40.0, 40.0);
    d.circle(c, 24.0, SEA[1]).tag("hud", 4);
    d.circle(c, 22.0, SEA[2]).tag("hud", 4);
    let north = Vec2::from_angle(-PI / 2.0 - own.heading);
    d.line(c, c + north * 20.0, FOAM).tag("hud", 4);
    hud::text(d, c + north * 30.0 - vec2(4.0, 4.0), "N", FOAM);
    let toward = sailing::wind_from(&world.tuning) + PI - own.heading;
    let w = Vec2::from_angle(toward);
    let (tail, head) = (c - w * 18.0, c + w * 18.0);
    d.line(tail, head, YELLOW).tag("hud", 5);
    let side = w.perpendicular() * 4.0;
    d.triangle(head + w * 2.0, head - w * 5.0 + side, head - w * 5.0 - side, YELLOW).tag("hud", 5);
}
