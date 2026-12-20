# Clanker Naval

A game on Clanker Engine, a 2D engine in Rust made for AI agents: everything is code or plain data, and every frame can be run, read, drawn and checked headless. A crew sails a ship of the line and lays her guns by eye. `docs/design.md` is the design, `docs/plan.md` where the work stands.

## Tools

- Clanker Engine, at `../clanker-engine`, used by path. Its guide, `../clanker-engine/docs/guide.md`, is how to make a game with it: read it first. The reference docs it links, and the source of its crates, are there too. Nothing else in that repository is about making a game.
- `cargo sim`, `cargo play` and `cargo ship`, the engine's tools for this game, in `tools/`.
- Rust 1.99.0, pinned by `rust-toolchain.toml`.
- No other crates in the game: a test fails if `[dependencies]` holds anything but `engine` and `serde`.

## The project

- The canvas is 640×360. The window scales it ×2, and screenshots ×1.
- The world is in metres and seconds: +x east, +y south, z up from the sea. Angles are radians, clockwise from east; the tuning speaks compass degrees. The deck view is 4 px a metre.
- The game steps at a fixed 60 Hz. Frame 0 is the state after `new`, frame N the state after N steps.
- `src/lib.rs` is the game, a `World` that implements the engine's `Game`, whose `NAME` is `naval` and `TITLE` `Clanker Naval`. `tuning.toml` holds its tuning, a table a system; `start` picks a start from `scenarios.rs`. Asset files are in `assets/`, made by `art/make_assets.py`.
- Modules: `angle` and `space` (angles, 2D/3D frames), `tuning`, `sailing` (ships, wind, the enemy's helm), `crew` (sailors, walking, stations), `gunnery` (guns, shot kinds, shells, hits on hull and rigging, damage, effects), `gun_crews` (both ships' crew pools, which side they stand at, laying and firing, and the captain's order), `damage` (leaks, water and list, masts, dismounted guns, repair parties and jobs), `gun_view` (the side view and its projection, the range ladder), `deck_view` (the top-down deck), `hud`, `scenarios`.
- Controls: walk with the arrows (right is forward, up is to port); `a` uses the ladder, the helm, a gun, the pumps or a repair job in reach (a leak, a dismounted gun, a mast). At the helm left and right steer, up and down set sail, `a` toggles the gun crews' order (hold fire, fire as she bears), `start` cycles the shot the crews load (round, chain, grape), `b` leaves. At a gun left and right train, up and down elevate, `a` fires, `start` cycles her shot, `b` stands down. At the pumps or a job `b` leaves; a finished job leaves by itself.
- The buttons are `left`, `right`, `up`, `down`, `a`, `b` and `start`. In the window: arrows or WASD, Space or Z for `a`, X for `b`, Enter for `start`. Game code reads `Input`, never keys.
- Co-op is up to `SEATS` (4) players over the engine's rollback netcode (`Netcode::Rollback`, play's `direct` feature, iroh). Every peer simulates the whole battle, so every seat's input goes through `step_players` and game code stays deterministic. A seat comes aboard on its first button press and goes below when away. A sim step must stay well under 1 ms (`tests/cost.rs`).
- Tests: `view`, `gunnery`, `crew`, `sailing`, `world`, `coop`, `combat` (the enemy firing back, damage, chain and grape), `damage` (leaks, list, masts, dismounted guns, repairs), `battles` (whole battles at `start = "helm"`: leaks and sinkings), `rollback` (2 and 4 peers in memory over the engine's `net` crate, checked against `sim`), `cost` and `dependencies`, with helpers in `tests/common`. `net` is a dev-dependency only.
- `Cargo.toml` pins the engine's commit in `[workspace.metadata.engine] rev`, and `.github/workflows/ship.yml` builds the game on GitHub for Windows, Linux and the browser from it.
- `NOTES.md` is what changed for the players, which each release carries and the launcher and the games page show: a draft under `# Next`, then each release's notes, newest first. The guide's "Release notes" has its shape.

## Working rules

- Change only this folder. The engine is read-only.
- Check the engine's API against its guide and source, not memory.
- Write tests with the code. A feature without a headless test is not finished.
- Keep tool output short by default, because it lands in an agent's context. Write full dumps to files.
- `cargo test` and `cargo lint` both pass when the work is done.
- Stage files by name and never throw away changes that are not yours: another session may be working here. `.claude/settings.json` denies the commands that would, `git add -A` and `git reset --hard` among them, and the reads of the owner's sign-in tokens.
- A change a player would notice adds its line under `# Next` in `NOTES.md`, in the player's words, in the commit that makes it. Before a release is tagged, `cargo ship notes TAG` makes the draft that tag's notes: commit it, then tag.

## Environment

- Windows 11. The default shell is PowerShell.
- The folder is a git repository on branch `main`.

## Commands

- `cargo test`: every test of the game.
- `cargo lint`: clippy on the game and its tools with warnings as errors. It enforces the bans that keep game code deterministic.
- `cargo sim run --input "right:40 right+a:20"`: run a script headless. It prints the frames and the hash, and writes the state, the events and the replay in `out/sim`. `--get PATH` prints one field of the end state, `--events all` the events.
- `cargo sim run --input "right:40" --shot end`: the same with a ×2 PNG of the end frame in `out/sim`. `--sheet every:10` puts up to 16 frames on one sheet, and `--pick X,Y` names every draw command that wrote that pixel.
- `cargo play`: the window, to play. R resets, F12 bookmarks the frame on screen, Esc quits. It applies edits to `tuning.toml` and the asset files as they are saved. An agent that opens it gives it `--out out/test/NAME`.
- `cargo sim assets` draws every sprite and map on one sheet, `cargo sim sound NAME` writes a sound as a WAV and a picture, `cargo sim check` and `cargo sim fuzz` check runs, and `cargo sim search` finds input that reaches a goal. `cargo sim run --help` lists every flag, and the guide has the rest.
- `cargo ship`: the game for people without Rust, in `out/ship`: a zip for this machine and a zip of the web page for itch.io. `cargo ship serve` plays the web page on localhost, and `cargo ship pin` pins the engine's commit for CI. The guide's "Shipping" has the rest.
- `python ../clanker-engine/scripts/sound_pick.py "a big dog barking once" --animal dog`: an animal's sound, cut from the engine's library of recordings that are free to use and ordered by the ear; `open` gives the owner a page to click each clip and pick one; `take CLIP ASSET` puts one in the game with its credit in `CREDITS.txt`, which `cargo ship` ships. An animal is a recording, never layers or sfxr. The guide's "Sound" has the rest.
