# Plan and status

The milestones are in `design.md`. This is where the work stands.

## Status, 2026-12-11

**M3 (the enemy fights back) is built and tested headless, with rollback sync checked in memory for 2 and 4 peers. M1 to M3 have not been played in the window or over a real network yet.** The game starts at `start = "open_sea"`; the other starts are for tuning and the tests.

### M3

- Built:
  - **Her gun crews** (`gun_crews.rs`): one `work` for both ships. Each ship has a pool of crews (`[ship] crews` ours, `[enemy] crews` hers), each at one gun (`GunCrew`), standing at the side toward her target (`engaged`). When the target passes more than 105 degrees off that beam, idle crews and then the far side's crews go to the new side, arriving after `shift_time` (`CrewShifted`). Her crews lay by the same `lay_with` as ours, with her own error (`[enemy] error_*`), and always fire as she bears.
  - **Her helm** (`sailing.rs`): inside her band she turns her nearer beam to us, edged up to 30 degrees to hold `[enemy] range`, still out of irons.
  - **Damage to our ship** (`gunnery.rs`): hits land on whichever ship they meet, ours too. Round and chain in the hull count to `hits_to_strike` (now 30) and leave a shot hole (`Scar`, up to 24 a ship); a struck ship's guns fall silent and she loses way.
  - **Chain and grape** (`gunnery.rs`): `Shot` on each gun (`shot` in her, `next_shot` after she fires). Chain is slower, aimed at the rigging (an oriented box around the masts, tested only for chain) and each hit there cuts `sail_power` by `rig_cut` down to `rig_floor`. Grape fires `grape_balls` balls with a random spread; every `grape_per_crew` balls in a hull kill the crew of the nearest gun on that side and deck (`CrewLost`). The computer loads by range (`enemy_shot`).
  - **Controls** (`crew.rs`): `start` at a gun changes that gun's shot (`choose_shot`: a loaded gun reloads in full, a loading one swaps free); at the helm it changes what the crews load (`ChoseShot`).
  - **Views**: the gun view shows the loaded shot or the one loading, our hull count, chain spinning near, grape and rigging strikes, her shot striking our own side, and a WE STRIKE OUR COLOURS banner. The deck view draws only manned guns' crews (crossing crews walk the centreline), shot holes on both hulls, and HULL, RIG and CREWS in the panel. A `scar_top` sprite was added (`art/make_assets.py`).
- Choices made are under "Defaults taken in M3" in `design.md`.
- Balance, headless at `start = "helm"`, three seeds: with our crews firing she strikes in about 34 s, having hit us 11 to 15 times; with our crews holding fire we strike in 100 to 120 s. She holds 300 to 350 m (the wind edge keeps her from her 500 m), so she fires chain from her weather deck and round below; grape comes only inside 160 m.
- Checks, as tests (51 in all, 13 new in `combat.rs`): she fires back and hits us in a minute; a ship with no crews never fires; 30 hits and we strike and our guns stay silent; her 6 crews stand at the engaged side and cross in `shift_time` when we cross her; 12 crews man all our guns; laid chain cuts her rigging, not her hull, and sail power falls to the floor; grape is a spread of 9 balls that kills crews and does not hole her; a lost crew leaves the nearest gun on that side silent; the computer's shot by range; `choose_shot`'s reload rules; `start` at a gun and at the helm; determinism and restore through a battle. `gunnery.rs` and `view.rs` tests now take her crews off so she does not answer. `cost.rs` now fires grape from every gun of both ships.
- Sync results (release build, `rollback.rs`, she now fires in every run): 2 peers, 2 to 6 frames of lag and 10% loss: no desync, about 0.7 frames resimulated a frame, deepest 7, never waited. 4 peers, same link: no desync, 1.6 to 1.7 a frame, deepest 8. 4 peers on a bad link (4 to 12 frames, 25% loss): no desync, 2.7 a frame, deepest 12, waited 10 to 18 frames in 900. Longest frame of rollback work 0.8 ms.
- **Frame cost**: a sim step with grape from all 24 guns in the air (216 balls, about 82 on average over 10 s), four seats and the crews firing costs about 0.01 ms, so a 12-frame rollback is about 0.12 ms.
- Screenshots: `docs/shots/m3_helm_damage.png` (the deck view at the helm mid-battle, hull 7/30), `docs/shots/m3_gun_view.png` (the port waist gun, our hull count).
- Not tested: `cargo play` in a window, and two machines over iroh.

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

- The owner plays M1 to M3 and judges: whether she is too hard or too easy (`[enemy] error_*`, `crews`, `range`; `[ship] hits_to_strike`); whether chain and grape feel worth loading; whether 15 s is right for crews to cross.
- M4, the damage model: the open question in `design.md`. M3's hull count, rigging cut and grape crew losses are placeholders for it.
- From M1 and M2, also to judge: whether laying a gun by eye and reading the splash is satisfying at 200 to 600 m; whether the enemy reads well enough on the ladder (`ladder_scale`, `vertical_scale`); the deck view's orientation; how good the AI crews should be (`[crew]`).
- A first co-op game over iroh on two machines, with `cargo play`.
