//! The deck view: the crew's ship from above, bow to the right, held still
//! while the sea moves past her. A sailor walks the deck she stands on, the
//! weather deck or the gun deck under it.

use engine::prelude::*;

use crate::angle::{self, PI};
use crate::crew::{self, Deck, PX_PER_M, Reach, Station};
use crate::damage::{self, Job, MAST_X, PUMP};
use crate::gun_crews::{self, Order};
use crate::gunnery::{self, Board, EffectKind, GUNS, GunCrew};
use crate::sailing::Ship;
use crate::hud::{self, BRASS, FOAM, RED, SAIL, SEA, WOOD, YELLOW};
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
        if gun.dismounted {
            // Off her carriage, slewed round and fallen inboard.
            let p = p - vec2(0.0, m.board.sign() * 4.0);
            d.sprite("cannon_top", p).frame(1).rotate(gunnery::bearing(i, gun) + 0.9).tag("dismounted", i);
            continue;
        }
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

    draw_damage(world, deck, d);

    // The crew of every seat on this deck: this seat's own sailor, and her mates
    // with their seat's number over them.
    for mate in world.crew.iter().filter(|m| m.aboard && m.deck == deck) {
        let (pos, facing) = match mate.station {
            Some(Station::Helm) => (crew::HELM, 0.0),
            Some(Station::Gun(i)) => (crew::gun_stand(i), gunnery::mount(i).board.beam()),
            Some(Station::Pump | Station::Mend(_)) | None => (mate.pos, mate.facing),
        };
        let working = matches!(mate.station, Some(Station::Pump | Station::Mend(_)));
        let frame = if working {
            (tick / 10 % 4) as u32
        } else if mate.stride == 0 {
            0
        } else {
            mate.stride / 8 % 4
        };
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

/// The banner when a ship strikes: sinking if the water took her.
pub fn strike_banner(ship: &Ship, ours: bool) -> &'static str {
    match (damage::water(ship) >= 0.999, ours) {
        (true, true) => "WE ARE SINKING",
        (true, false) => "SHE IS SINKING",
        (false, true) => "WE STRIKE OUR COLOURS",
        (false, false) => "SHE STRIKES HER COLOURS",
    }
}

/// What shot has done to our ship on the deck shown, and her people at it:
/// the sea through the leaks and the pumps on the gun deck, fallen masts on
/// the weather deck, and her repair parties at their jobs.
fn draw_damage(world: &World, deck: Deck, d: &mut DrawList) {
    let own = world.own_ship();
    let tick = world.tick;
    if deck == Deck::Lower {
        // Water sloshing on the low side once there is some, under the pumps
        // and the leaks.
        let water = damage::water(own);
        if water > 0.05 {
            let low = if damage::list(own, &world.tuning) >= 0.0 { 1.0 } else { -1.0 };
            let width = 4.0 + 60.0 * water;
            let y = CENTER.y + low * (24.0 - width / 2.0) - width / 2.0;
            d.rect(Rect::new(CENTER.x - 70.0, y, 120.0, width), Color::rgba(42, 110, 140, 90)).tag("bilge", 0);
        }
        // The pumps: two brass barrels on the centreline.
        let p = to_screen(PUMP);
        d.rect(Rect::new(p.x - 8.0, p.y - 5.0, 16.0, 10.0), WOOD[0]).tag("pump", 0);
        d.circle(p + vec2(-4.0, 0.0), 3.0, BRASS[1]).tag("pump", 0);
        d.circle(p + vec2(4.0, 0.0), 3.0, BRASS[1]).tag("pump", 0);
        d.line(p + vec2(-4.0, -6.0), p + vec2(4.0, -6.0), BRASS[0]).tag("pump", 0);
        // The sea spurting in at every leak, pulsing.
        for leak in &own.leaks {
            let Some((_, at)) = damage::place(own, Job::Leak(leak.id)) else { continue };
            let p = to_screen(vec2(at.x, leak.board.sign() * crew::hull_half_width(at.x)));
            let pulse = (tick / 6 + u64::from(leak.id)) % 3;
            let r = 3.0 + pulse as f32;
            let inward = vec2(0.0, -leak.board.sign() * (2.0 + pulse as f32 * 2.0));
            d.circle(p, r + 1.0, SEA[2]).tag("leak", leak.id);
            d.circle(p, r, SEA[5]).tag("leak", leak.id);
            d.circle(p + inward, r - 1.0, SEA[6]).tag("leak", leak.id);
            d.circle(p + inward * 1.6, 1.5, FOAM).tag("leak", leak.id);
        }
    } else {
        // A fallen mast: its stump, and the mast and its yards over the side,
        // or the jury mast in its place.
        for (m, mast) in own.masts.iter().enumerate() {
            if !mast.down {
                continue;
            }
            let foot = to_screen(vec2(MAST_X[m], 0.0));
            if mast.jury {
                d.circle(foot, 2.0, WOOD[3]).tag("jury", m as u32);
                d.line(foot - vec2(0.0, 18.0), foot + vec2(0.0, 18.0), WOOD[3]).tag("jury", m as u32);
                continue;
            }
            let over = to_screen(vec2(MAST_X[m] - 6.0, 14.0));
            d.circle(foot, 3.0, WOOD[0]).tag("fallen", m as u32);
            d.line(foot, over, WOOD[2]).tag("fallen", m as u32);
            d.line(foot + vec2(0.0, 1.0), over + vec2(0.0, 1.0), WOOD[1]).tag("fallen", m as u32);
            let mid = (foot + over) / 2.0;
            d.line(mid - vec2(14.0, -4.0), mid + vec2(14.0, -4.0), WOOD[2]).tag("fallen", m as u32);
            d.rect(Rect::new(over.x - 6.0, over.y - 3.0, 14.0, 6.0), SAIL[0]).tag("fallen", m as u32);
        }
    }
    // The repair parties, each at its job on this deck, at work.
    for (n, job) in damage::party_jobs(world, 0).into_iter().enumerate() {
        let Some((at_deck, at)) = damage::place(own, job) else { continue };
        if at_deck != deck {
            continue;
        }
        let at = vec2(at.x, at.y * 0.8);
        let frame = ((tick / 10 + n as u64) % 4) as u32;
        d.sprite("crew_top", to_screen(at)).frame(frame).rotate(angle::FRAC_PI_2).tag("party", n as u32);
    }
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
    hud::panel(d, Rect::new(6.0, 6.0, 252.0, 80.0));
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
    let water = damage::water(own);
    let list = angle::deg(damage::list(own, t));
    let flooding = !own.leaks.is_empty() || water > 0.005;
    let side = if list > 0.05 {
        " STBD"
    } else if list < -0.05 {
        " PORT"
    } else {
        ""
    };
    hud::text(
        d,
        vec2(12.0, 70.0),
        format!("WATER {:.0}%  LEAKS {}  LIST {:.1}{side}", water * 100.0, own.leaks.len(), list.abs()),
        if flooding { RED[2] } else { FOAM },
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
            hud::big(d, SCREEN_W / 2.0, 60.0, strike_banner(own, true), RED[2]);
        } else if enemy.struck {
            hud::big(d, SCREEN_W / 2.0, 60.0, strike_banner(enemy, false), YELLOW);
        } else if enemy.hits > 0 {
            hud::text(d, vec2(272.0, 10.0), format!("HITS {}/{}", enemy.hits, t.ship.hits_to_strike), FOAM);
        }
    }

    // What the sailor can do here.
    let taken = crew::taken_by_others(world, seat);
    let hint = match sailor.station {
        _ if !sailor.aboard => "PRESS ANY BUTTON TO COME ON DECK".to_string(),
        Some(Station::Pump) => format!("PUMPING, WATER {:.0}%  B LEAVE", damage::water(own) * 100.0),
        Some(Station::Mend(job)) => {
            format!("{} {:.0}%  B LEAVE", damage::job_doing(own, job), damage::progress(own, job, t) * 100.0)
        }
        Some(Station::Helm) => {
            let next = own.order.toggled().name();
            let shot = own.shot.next().name();
            format!("ARROWS STEER AND SAIL  A {next}  START {shot}  B LEAVE")
        }
        _ => match crew::in_reach(own, sailor.deck, sailor.pos, t.deck.reach, &taken) {
            Some(Reach::Pump) => "A MAN THE PUMPS".to_string(),
            Some(Reach::Mend(job)) => format!("A {}", damage::job_name(own, job)),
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
            Some(Station::Pump) => "PUMPS".to_string(),
            Some(Station::Mend(job)) => damage::job_doing(world.own_ship(), job).to_string(),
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
