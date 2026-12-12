# Clanker Naval: Design Direction

From the owner's design chat of 2026-11-30 ("Multi-perspective naval combat game") and the turns after it on 2026-12-11. The chat's own file was not read here; this is built from the summary passed on with the work. Where this file and the chat disagree, the chat is the owner's word, and this file is fixed to match.

## Pitch

A crew of two to four friends sails and fights one ship of the line together. Each player stands somewhere aboard and sees what that place sees: the helmsman the ship from above, a gun captain the sea through his gun port. Nobody sees everything. A broadside is laid by eye, corrected by the splashes, and fired by people who have to talk to each other.

## Pillars

1. **You see what your post sees.** The view is the station. The deck from above for walking, the helm and the rigging; the sea from the side for a gun. No minimap that knows more than the crew.
2. **What you see is what you hit.** The gun view is a true projection of the 3D sea: a ship's place on the screen is her bearing and her size is her distance, and a shell laid on her by eye flies there. Tuning may exaggerate the picture; it never lies about it.
3. **Range is learned, not read.** There is no range number. Distance reads from the range ladder (the enemy drawn at the size she would look) and from where the splashes fall.
4. **A crew, not a squad.** Co-op only. The ship is everyone's; empty gun seats are worked by AI crew under the same rules.
5. **The same rules for every ship.** The computer's ships sail by the same wind and fire the same shells, with a crew pool in place of players.

## Core loop

Sail into a position with the wind, man the guns, lay them by eye on a target in the view, fire, read the splash, correct, fire again, until she strikes. Then (later milestones) repair, sail on, meet the next.

## Systems

### The sea and the wind

- World units are metres and seconds. +x east, +y south, z up from the sea; angles are radians, clockwise from east, as the engine has them. Tuning speaks compass degrees.
- One wind over the whole sea, from a compass direction at a speed. M1's wind is steady.
- A ship's speed is her top speed × the polar (the share the wind gives her at her angle off it: nothing inside 45 degrees, most on a beam reach) × her sail setting × the wind's strength over a reference, eased in over `accel_time`. She turns at `turn_rate`, slower with less way on.

### The ship

- One baseline ship: a two-decker of 46 m by 13 m, 12 guns, 6 a side, 3 on the weather deck and 3 on the gun deck under it, a helm and rigging.
- The deck view shows her from above, bow to the right, held still at the screen's middle while the sea moves past. Each player walks the deck they are on; a ladder joins the two decks. The helm is on the weather deck.
- She rolls with the swell, a slow sine (`roll_deg`, `roll_period`). The roll lifts one battery and dips the other, and that changes where a shot goes.

### The guns and the gun view

- A gun trains `arc_deg` either side of her beam and elevates between `elev_min_deg` and `elev_max_deg`, at set rates, and reloads in `reload` seconds.
- **The gun view** looks out along the gun's beam. Across the screen is relative bearing with the beam in the middle: a port gun has the bow on the right, a starboard gun on the left, so the two are mirror images by one formula. Down the screen is the angle below the horizon, so elevation is up and a far ship sits nearer the horizon.
- **The view is wider than the arc on purpose.** The port arc is about 8 to 10 o'clock; the view about 6:30 to 11:30. A ship outside the arc is seen, and the gun cannot bear on her: the crew has to turn the ship.
- The lower battery's eye is lower, so it sees more hull and water; the upper battery's view has more rigging and sky.
- **The range ladder**: the enemy is drawn with one of 13 sprites made for distances, from a hull 320 px long to 4 px, the one nearest to how long her hull would really look. The owner asked for many zoomed in and out sprites for this.
- **Shells** fly in three axes under gravity, with the ship's own way added, for seconds at long range. A shell that meets a hull before the sea hits her; one that meets the sea splashes, and the splash is the range cue. Ammunition is round, chain and grape (M3): chain is slower, shorter and cuts rigging; grape is a spread of small balls that kills gun crews.

### Damage

- M1: hit points. A hull hit counts; at `hits_to_strike` she strikes her colours. See the open questions.
- M3: both ships take the same damage. Round and chain in the hull count toward `hits_to_strike` (30); chain in the rigging cuts sail power; grape costs gun crews. The full model (where hits land, repairs, shot-away rigging, listing) is M4.
- M4: where a hit lands matters. Low in the hull it springs a leak; water slows her and lists her toward the leaks, and too much founders her. Beside a gun it may dismount her. Chain cuts the nearest mast's rigging until the mast goes by the board. Repair parties, and any friend who lends a hand, plug leaks, jury-rig masts, remount guns and splice rigging; friends can also man the pumps. Hull hits still count toward striking.

### The computer's ships

- Sail by the same rules. M1's captain holds a course, closes from beyond `far`, opens inside `near`, and keeps out of irons. Its crew is an abstract pool of gun crews (M3) that works her guns under the same rules as ours, at the side she fights. From M3 she turns to hold her broadside at about `range`.

### The crew and multiplayer

- 2 to 4 players a crew (the engine allows 8), on the engine's rollback netcode over iroh, co-op only. The owner chose this over SpacetimeDB on 2026-12-11.
- Rollback may step one frame up to 12 times, so a sim step must stay well under ~1 ms.
- AI crew fill empty gun seats.

## On Clanker Engine

- **Canvas** 640×360. The deck view is 4 px a metre.
- **Determinism.** All state is in `World`, which is cloned and serialized; only the engine's `trig` functions; ids from `Ids`; random draws from the world's `Rng`. Every seat's input goes through `step_players`, so a seat's sailor is state like any other and rollback has nothing extra to keep.
- **Controls.** Walking: arrows (right is forward, up is to port). `a` uses what is in reach: the ladder, the helm or a gun. At the helm: left and right steer, up and down set sail, `b` leaves. At a gun: left and right train, up and down elevate, `a` fires, `b` stands down.
- **Numbers live in `tuning.toml`**, a table a system.
- **Assets** are the engine's `.sprites` files made by `art/make_assets.py`, with the shared palette.

## Out of scope

- PvP and SpacetimeDB.
- A minimap, a range readout or anything that shows the crew more than their posts can see (pillars 1 and 3), unless a rangefinder or spotter is chosen.
- More than one player's ship per crew.

## Milestones

Build in order. Each ends with its checks passing headless and the owner having played it.

**M1: One ship, one target (built, see `plan.md`).** One player ship and one AI ship on open sea. Sailing with a simple wind; walking the two decks; the helm; manning a gun switches to its side view with the bearing projection right, port and starboard mirrored; a target outside the arc is seen and not fireable; firing with elevation, a 3D ballistic shell, a splash on a miss, a hit on the hull; the range ladder for apparent distance.

- Checks: bearings project to the right column, port and starboard mirrored; the arc fits inside the view; a target forward of the arc is drawn and no elevation hits her; a shell's range matches the textbook within 1%, and flies for seconds; a short shot splashes and a laid one hits; the roll changes the range; the ladder steps down with distance and is within a step of the truth; a step costs well under a millisecond with two broadsides in the air; the same input plays the same game and a snapshot restores it.

**M2: Co-op.** Two to four seats over the engine's rollback netcode (play's `direct` feature, iroh). Each seat draws its own station. AI crew on the empty guns of our ship, firing on a captain's order.

**M3: The enemy fights back.** The computer's crew pool works her guns under the same rules. Damage to our ship. Chain and grape shot.

**M4: Damage and repair.** The chosen damage model (open question), the crew's repairs, sails and rigging that can be shot away, the ship slowing and listing.

**M5: Ship classes and more sea.** More than one class (open question), several enemies, a better wind (open question).

**M6: Boarding** (open question).

## Settled

By the owner:

- **Co-op only, on the engine's own netcode** (iroh), not SpacetimeDB. 2026-12-11.
- **Many zoomed in and out sprites** for distance: the range ladder. 2026-12-11.
- **The preview looks right**, except the below-deck view of the cannon, to be reworked as the game goes. 2026-12-11.

Defaults taken in M1, each easy to retune, for the owner to keep or change:

- **Deck view is ship-up, bow to the right, the ship still and the sea moving.** The other choice is north-up with the ship turning.
- **Off-screen ships are a flag at the screen's edge**, with no distance.
- **True perspective**: `vertical_scale = 1`, `ladder_scale = 1`. Either can exaggerate the picture.
- **No air drag.** Ranges are the vacuum's: 3 degrees reaches about 520 m in 2.4 s, 10 degrees about 1,700 m in 7.8 s.
- **Hit points**: 12 hull hits and she strikes.
- **The enemy keeps a distance band** (220 to 1,300 m) and does not fire.
- **Round shot only.**
- **One seat**, with every system already keeping state per seat. (M2 made it four.)

Defaults taken in M2, each easy to change:

- **Four seats**, under the engine's cap of eight. A seat no one plays has no sailor; seat 0 starts on deck, the others come aboard at the helm's side on their first button press and go below when they leave.
- **The captain is whoever has the helm.** At the helm `a` toggles the gun crews' order between HOLD FIRE and FIRE AS SHE BEARS; there is no separate captain seat.
- **AI gun crews work only the guns no friend mans**, on both batteries. Each lays on the nearest enemy with the true lead and the roll taken out, plus a random error drawn fresh after each shot (1 degree in train, 0.25 in elevation, `[crew]` in `tuning.toml`), and fires when laid within 0.15 degrees, loaded and in range. They aim 2.5 m above the sea.
- **Two friends never share a station**: a gun or the helm someone holds is out of reach for the others.
- **No one may join a battle already running.** A seat whose player drops goes below and the AI takes her gun back.

Defaults taken in M3, each easy to change in `tuning.toml`:

- **Both ships have a pool of gun crews**, ours 12 (every gun) and hers 6 (one broadside). A crew works one gun; the pool stands at the side toward the target. When the target passes more than 105 degrees off that beam, crews cross to the other side, taking `shift_time` (15 s) to get there.
- **Her crews lay by our rules with a wider error**: 2 degrees in train and 0.6 in elevation (1 until after M4), against our crews' 1 and 0.25. She always fires as she bears. Since M4 her crews aim round shot at our waterline, 0.6 m up (`[enemy] aim_height`), to hole us; ours still aim 2.5 m up.
- **She steers to fight**: inside her band she turns her nearer beam to us, edged up to 30 degrees toward or away to hold about 500 m, and still keeps out of irons.
- **30 hull hits and a ship strikes**, ours included (M1 had 12, when only she was hit). A struck ship's guns fall silent and she loses way. There is no game-over screen yet: a banner says WE STRIKE OUR COLOURS.
- **Chain** flies at 70% of round shot's speed and is aimed 20 m up, at her rigging (a box 36 × 18 × 42 m around her masts). Each hit in the rigging takes 4% of her sail power, down to a floor of 35%. Chain that hits the hull counts as a hull hit.
- **Grape** is 9 balls at 80% speed, spread 1.2 degrees. Every 4 balls in her hull kill one gun crew, from the gun nearest the strike on that side and deck. Grape does not count toward striking.
- **What the computer loads**: grape inside 160 m, chain from the weather deck inside 450 m, round shot beyond.
- **Start changes the shot**: at a gun, that gun's; at the helm, what the crews load. A gun already loaded with other shot is drawn and reloaded (a full reload); a gun still loading takes the new shot at no cost.
- **Damage shows** as shot holes along the hull in the deck view (up to 24 a ship), our hull, rigging and crews in the deck view's panel, our hull count in the gun view, and her shot striking our side and rigging in the gun view.

Defaults taken in M4, each easy to change in `[damage]` of `tuning.toml`:

- **Leaks below 1.2 m**: a round or chain hit in the hull at or below `waterline` springs a leak there, up to 8 a ship. Every hull hit still counts toward the 30 that strike her.
- **Water is a share of what founders her**, kept per side. A leak lets in 0.8% a second (alone, about 2 minutes to founder), her pumps worked by idle hands take out 0.2% a second, and each friend at the pumps 0.4% more. At 100% she founders and strikes.
- **Water slows her**, up to 60% of her speed lost as she founders.
- **She lists toward the water**: 12 degrees with it all on one side. The list is part of her roll, so it moves where her shot falls (a list away from the target lifts her guns) and the AI crews lay for it. Past 4 degrees the gun deck's ports on the low side are shut.
- **Three masts** with shares of her sail of 30%, 45% and 25% (fore, main, mizzen). Chain cuts the standing mast nearest where it strikes; each cut takes 10% of that mast's share, and 8 cuts bring it down. Her sail power never drops below 20%. A jury mast gives back half a fallen mast's share. (M3's 4% a hit down to 35% is gone.)
- **Guns dismount** when a hull hit lands within 2 m fore or aft of a gun, at her height (1.5 m either way) and on her side, 40% of the time. Whoever mans her is thrown clear.
- **Two repair parties a ship**, each at one job, worst first: leaks; a fallen mast's jury rig; dismounted guns, the engaged side first; then cut rigging. A leak takes 15 s of work, a gun 20 s, a cut 8 s, a jury mast 45 s. A party never doubles up with a friend's job; it takes the next.
- **Friends lend a hand with `a`**: by the pumps on the gun deck, by a leak or a dismounted gun, or by a mast on the weather deck. One second of work a second; a finished job puts them back on their feet, and `b` leaves.
- **A ship that founders strikes** with a banner of its own (WE ARE SINKING, SHE IS SINKING). There is still no game-over screen.

## Open questions

- **A rangefinder or spotter.** Pillar 3 says range is read from the ladder and splashes. Does a crew role (a spotter aloft, a midshipman with a glass) give a number, a better look, or nothing?
- **The wind model.** Steady (M1), gusts, shifts over a battle, or wind shadow from another ship's sails.
- **Ship classes.** How many, what changes (guns, decks, speed, turning), and whether a crew chooses.
- **Boarding.** In or out, and if in, how a melee works with the station views.
- **The below-deck cannon look.** The owner does not love the gun deck's view through the port. To rework.
- **How far the AI crew goes.** Only empty gun seats, or also the helm and the sails when nobody takes them.

## What changed from the chat

- **SpacetimeDB is out**, by the owner's word on 2026-12-11; multiplayer is the engine's rollback netcode.
- **The guns are numbered** 0 to 11: weather deck 0 to 5, gun deck 6 to 11; each deck port 0 to 2 then starboard 3 to 5, aft to fore.
