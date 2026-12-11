# Plan and status

The milestones are in `design.md`. This is where the work stands.

## Status, 2026-12-11

**M2 (co-op) is built and tested headless, with rollback sync checked in memory for 2 and 4 peers. Neither M1 nor M2 has been played in the window or over a real network yet.** The game starts at `start = "open_sea"`; the other starts are for tuning and the tests.

### M2

- Built:
  - **Seats** (`lib.rs`, `crew.rs`): `SEATS = 4` and `Netcode::Rollback`; the tools build play with the `direct` feature (iroh). A seat no one plays holds no sailor. Any button brings a seat aboard beside the helm (`Mustered`); a seat that goes away leaves its station, centres the rudder if it had the helm, and goes below (`WentBelow`). A gun or the helm someone holds is out of reach for the others.
  - **The captain's order** (`gun_crews.rs`): whoever has the helm presses `a` to toggle HOLD FIRE and FIRE AS SHE BEARS (`Ordered`). The order shows in both views' HUD.
  - **AI gun crews** (`gun_crews.rs`): every gun no friend mans is laid on the nearest enemy that has not struck, with the lead of both ships' motion, the roll taken out and a fresh random error after each shot; it fires on the order when laid, loaded and in range. A friend who takes a gun takes it from the crew, and the crew takes it back when the friend leaves.
  - **Each seat's view**: a seat draws its own station, the gun view at a gun and the deck view elsewhere. The deck view draws the gun crews at their guns, friends as P1 to P4, and a crew list under the compass.
- Choices made are under "Defaults taken in M2" in `design.md`.
- Checks, as tests (38 in all, 12 new): `coop.rs` (9: mustering and going below, two seats never share a station, each seat's view, the crews hold fire then fire on the order and stop again, zero-error crews hit at 250, 450 and 700 m, the AI takes back a gun a player leaves, a helmsman who goes away centres the rudder, the starboard battery answers a ship to starboard, determinism and restore with four seats); `rollback.rs` (3: peers in memory over the engine's `net` crate with lag and loss, each must settle the same inputs as every other, never desync, end on the same state `sim` gives for those inputs, and have aboard exactly the seats played).
- Sync results (release build): 2 peers, 30 s, 2 to 6 frames of lag and 10% loss: no desync, about 0.7 frames resimulated a frame, deepest rollback 7 frames, never waited. 4 peers, same link: no desync, 1.7 resimulated a frame, deepest 8. 4 peers on a bad link (4 to 12 frames, 25% loss): no desync, 2.7 a frame, deepest 12, waited 10 to 18 frames in 900.
- **Frame cost**: a sim step with four seats aboard, the crews firing and about 12 shells in the air costs about 0.0045 ms, so a 12-frame rollback is about 0.05 ms, far under the 16.7 ms frame.
- Screenshots of three seats in one run: `docs/shots/coop_seat1_gun.png`, `coop_seat2_helm.png`, `coop_seat3_deck.png`.
- Not tested: `cargo play` in a window, and two machines over iroh. The tools build with the `direct` feature.

### M1

- Built:
  - **Sailing** (`sailing.rs`): one steady wind, the polar table, three sail settings (furled, battle, full), a rudder, way that builds and fades over `accel_time`, and turning that slows with less way. The computer's captain keeps between `near` and `far` and out of irons.
  - **The crew on deck** (`crew.rs`): a sailor walks the deck she is on, inside the bulwarks of the hull drawn; `a` near the ladder changes deck, near the helm takes it, near a gun mans it. At the helm the arrows steer and set sail.
  - **Guns** (`gunnery.rs`): 12 guns on two decks; train ±30 degrees, elevate −4 to +12, reload 8 s. A fired shell flies by exact constant-gravity steps with the ship's way added; each step's segment is tested against every other hull (an oriented box) and the sea, nearest first. A hit or a splash is an event and a drawn effect. 12 hits and she strikes.
  - **The gun view** (`gun_view.rs`): relative bearing across (`x = 320 + offset × 244.5 px/rad`), so port and starboard are mirror images; angle below the horizon down; the horizon moved by the roll. The enemy drawn by the range ladder, facing the way she is heading; splashes, hits and muzzle smoke near, mid or far by distance; the arc as a brass bracket under the horizon, with the gun's train as a tick and her bore as a crosshair. The HUD names the gun, her elevation and train, and the reload.
  - **The deck view** (`deck_view.rs`): the ship still at the screen's middle, bow right, the sea and the wake moving past; the deck she is on, with its six guns turned as they are trained; the enemy if near, else a flag at the screen's edge; course, speed, sails, point of sail, wind, a compass, and the prompt for what is in reach.
  - **Starts** (`scenarios.rs`): `open_sea`, `port_gun`, `starboard_gun`, `lower_gun`, `target_forward` (the enemy 40 degrees off the bow, outside the port arc), `helm`.
- Choices made, each in `tuning.toml` and listed under "Defaults taken in M1" in `design.md`: ship-up deck view; a flag at the edge for a ship off the screen; true perspective; no drag; hit points; the enemy's band and no enemy fire; round shot only; one seat.
- Numbers: top speed 5 m/s (about 10 knots), muzzle speed 220 m/s, gravity 9.81, roll 1.5 degrees over 7 s, the view 150 degrees wide, eye 6.5 m on the weather deck and 3.5 m below. The starts put the enemy 300 m off the beam, where her hull reads 44 px (`enemy_r07`).
- Checks, as tests (26): `view.rs` (bearings to columns, port and starboard mirrored, the arc inside the view, a ship forward of the arc seen but never hit at any elevation, the ladder monotonic and within a step of the truth, elevation up the screen, the roll lifting one battery); `gunnery.rs` (ranges within 1% of the textbook and seconds in the air, a short shot splashes and the first hit comes at the elevation the textbook gives, 12 hits strike, reload, the roll changes the range); `crew.rs` (walk to a gun and man it and the view changes, the ladder to the lower battery, the helm sets sail and turns her, the deck's edges hold); `sailing.rs` (in irons she stops, a beam reach is fastest, the enemy keeps her band); `world.rs` (assets, every start, what each view draws, determinism and snapshot restore, a fuzz of random input on three starts); `cost.rs`.
- **Frame cost**: a sim step with 24 shells fired (both ships' broadsides) costs about 0.0006 ms on the build machine, so 12 resimulated frames are under 0.01 ms.
- Not built in M1: the enemy firing; chain and grape; damage beyond a hit count; sounds; sails or rigging work beyond the sail setting at the helm.
- Looked at on screen only as headless screenshots (`cargo sim run --shot`); `cargo play` was not run.

## Next

- The owner plays M1 and M2 and judges: whether laying a gun by eye and reading the splash is satisfying at 200 to 600 m; whether the enemy reads well enough on the ladder (`ladder_scale`, `vertical_scale`); the deck view's orientation; how good the AI crews should be (`[crew]`).
- A first co-op game over iroh on two machines, with `cargo play`.
