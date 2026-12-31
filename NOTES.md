<!-- What changed in each release, in players' words, the newest first (A139
of the engine). The release carries this file, and the launcher and the games
page show it beside the game. Players never see Next.

A change a player would notice adds its line under Next in the commit that
makes it: one line each, the game's words and not the code's, and no "we".
Before a release is tagged, `cargo ship notes v0.3` makes Next the notes of
v0.3, dated today, and commits nothing. -->

# Next

## Gameplay

## Interface

## Fixes

# v0.5 · 2026-12-31

## Interface

- The launcher shows how long you have played, without the menu, pauses, the wait to come on deck and the time after a ship has struck. It counts from this version on.

# v0.4 · 2026-12-25

## Interface

- The game is called Naval now, and no longer Clanker Naval.

# v0.3 · 2026-12-23

## Interface

- The game has its own icon, in its window and on the taskbar.

# v0.2 · 2026-12-19

## Gameplay

- A build for Macs with Apple silicon, in the launcher and on the release page.

# v0.1 · 2026-12-16

## Gameplay

- Sail a two-decker against one enemy ship: walk the decks, take the helm, man any of twelve guns and lay them by eye on the enemy, reading the splashes.
- Sail with up to three friends: each of you mans your own station, and press any button to come on deck.
- Gun crews work every gun no one mans. They hold fire until whoever has the helm presses A to fire as she bears, and press it again to hold fire.
- The enemy fights back: her crews work her guns, her shot holes your hull, and after 30 hits you strike your colours.
- Load round, chain or grape: press Start at a gun to change its shot, or at the helm to change what the gun crews load. Chain cuts her rigging and slows her; grape kills her gun crews.
- The enemy turns to bring her broadside to bear, and her crews cross to the side she fights, which takes them a while.
- Shot below the waterline springs leaks: water slows the ship and lists her, a hard list shuts the gun deck's ports on the low side, and too much water sinks her.
- Masts can be shot away with chain, and guns knocked off their carriages, on both ships.
- Repair parties plug leaks, remount guns, splice rigging and rig a jury mast. Press A by the pumps to man them, or by any damage to lend a hand.

## Interface

- A crew list under the compass shows where each friend is aboard, and friends on deck show their number.
- The deck view shows your hull, rigging and how many gun crews you have left, and shot holes in both ships' sides.
- The gun view shows what each gun is loaded with, and enemy shot striking your own ship.
- The deck view shows leaks, water below, the pumps, the repair parties at work, dismounted guns and fallen masts, with your water, leaks and list in the panel.

## Fixes

- The enemy's lost masts show in the gun view: a stump with the mast over the side, or her jury mast.
- The enemy aims at your waterline, so her shot springs leaks and can sink you.
