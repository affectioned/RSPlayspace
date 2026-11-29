# Design

## The offset

SteamVR places the standing universe with its zero pose `Z` (standing →
raw tracking). Room setup's zero pose is the **base** `B`. RSPlayspace
keeps an **offset** `O = T(x, y, z) · Ry(yaw)` in the base frame and
shows `Z = B · O`:

- standing: `B · O`
- seated: `B · O · B⁻¹ · Bs` (the seated universe moves with standing)

Only yaw is ever turned, so the floor stays level. Pitch, roll, lying-down
play and per-device offsets can't be done through the universe origin;
they need a driver and are out of scope.

## How it reaches SteamVR

| When | What |
|---|---|
| Start | hide preview, revert working copy; put back a crashed run's room (`offsets.room`); read the base (validated) |
| Offset changes | set working standing + seated zero poses, show preview |
| Still for 0.3 s | commit the offset to Live (SteamVR's dashboard and laser use the live room, not the preview), remember the base in `offsets.room` |
| Offset back to zero | preview the base at once, commit it once still |
| Fix floor / Undo | set the new base, commit Live, re-read |
| Exit (SteamVR quit) | commit the base back, hide preview, revert |

Nothing is committed during motion. Collision bounds aren't edited: SteamVR
keeps them in the room while the preview moves the origin.

### Headsets that own their room setup (Steam Frame)

Measured on a Steam Frame (SteamVR 2.18.4): a Live commit is undone ~10 ms
later, `StandingZeroPoseReset` echoes arrive every ~1.5 s, and the live
pose sometimes becomes one of our previews (current or from earlier in a
drag). So on headsets that recenter by themselves, or that undo a commit:

- never commit: moves stay a preview, Fix floor goes into the offset's height;
- a zero-pose event whose live pose is the base or any preview from the
  last 10 s is ours, not a recenter (reading those as recenters dropped the
  user to the floor or moved them metres away);
- while the SteamVR dashboard is open the preview is hidden, so the
  dashboard (placed from the live room) opens in reach.

Filed as [openvr#1939](https://github.com/ValveSoftware/openvr/issues/1939).

## Grabbing

Each frame, the hand's raw pose now and last frame give the new offset
that keeps the grabbed point (and, with turning, the hand's heading)
still in the game. Raw space doesn't move with the offset, so there's no
feedback. A frame with a jump over 100 m is a tracking glitch: dropped,
and the next frame carries on from the new spot. A hand that loses
tracking holds the world still until it's back. The last hand to press
grab wins; letting go hands over to the other hand if it's still held.

The SteamVR dashboard being open freezes all motion.

## Recenters

A zero-pose reset means SteamVR (or the headset) moved the centre.

- **Reset:** revert, read the new base, clear the offset.
- **Keep:** inside-out headsets like the Steam Frame send resets in bursts
  while relocalising, and even in reaction to the preview changing.
  Re-syncing on each one fights SteamVR. RSPlayspace waits until no reset
  has arrived for 1.5 s and you aren't grabbing, then reverts, reads the
  new base and re-applies the offset on it.
- **Automatic:** Keep on headsets whose model, maker or type mentions
  "frame", Reset elsewhere.

Zero poses are rejected if any value isn't finite, a rotation row is more
than 0.1 off unit length, or a translation is over 39.9 km (Frame getters
sometimes return garbage). A rejected pose never becomes the base.

## Room setup

Room setup starting pauses everything (preview hidden, working copy
reverted). When it commits, the new room becomes the base and the offset
is cleared.

## Fix floor

The lower controller is the one on the floor. Its height in the room frame
is sampled once; its roll is averaged over 25 frames to tell face up from
face down. The controller's rest height (Index 2.85 cm face up, 3.1 cm face
down; Vive wand 6.2 / 0.6 cm; others 0) is subtracted, and the base moves
by the rest. Before the first fix the original standing zero pose is saved;
Undo commits exactly that back.

## Auto-turn

Walls are the bottom edges of SteamVR's collision quads, in the room
frame. A wall within the trigger distance (0.4 m) fires once, and re-arms
only after you're 0.15 m further away. A wall behind you (90° or more) is
ignored. The turn leaves you heading along the wall:

1. In a corner (a neighbouring wall is close too): the way along the wall
   that leads away from the other wall.
2. Facing the wall (within 15°) and twisted more than the untwist
   threshold: the way that unwinds the cable.
3. Otherwise the shorter way.

Smooth style turns at a set speed in real time (degrees per second), never
per frame. The cable counter adds up per-frame changes of the head's room
heading; a tracking gap keeps the last heading, and a recenter's turn of the
room frame isn't counted.
