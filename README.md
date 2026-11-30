# RSPlayspace

Move, turn and level your SteamVR playspace. A free, open-source
**OpenVR Advanced Settings (OVR Advanced Settings) alternative** for its
playspace features (space drag, offsets, fix floor, auto-turn), from the
RSOverlay family, written in Rust. It imports your OVRAS settings.

> Public beta. Steam release planned. Tested on a Steam Frame (with its
> own and Index controllers); other headsets are covered by simulated
> tests and should work. Reports welcome:
> [issues](https://github.com/rsvr-apps/RSPlayspace/issues).

![Move: grab the world, nudge the offset, choose what a recenter does](docs/store/dashboard-move.png)

| | |
|---|---|
| ![Turn: snap and smooth turn, cable counter](docs/store/dashboard-turn.png) | ![Auto-turn: walk up to a wall and the world turns](docs/store/dashboard-autoturn.png) |
| ![Fix floor with undo](docs/store/dashboard-floor.png) | ![Profiles: saved offsets, coming from OpenVR Advanced Settings](docs/store/dashboard-profiles.png) |

<sub>Everything at a glance: [overview.png](docs/store/overview.png). Real UI
renders with demo values; see [docs/store](docs/store/README.md).</sub>

## Why RSPlayspace

OpenVR Advanced Settings is a big settings suite, and I only used its playspace mover. Its issue tracker has years of playspace reports: the space snapping back, recenters fighting the offset, bounds drifting. And headsets that recenter themselves, like the Steam Frame, need offsets that survive those recenters.

RSPlayspace does only the playspace part (drag, turn, fix floor, auto-turn), written from scratch with those reports in mind, in a small native app that brings your OVR Advanced Settings settings over on first start.


## Features

- **Grab the world:** hold the grab button (B on Index, Y / B on Touch,
  menu on Vive, Y / d-pad up on Steam Frame) and pull the world around
  you. Grab with the other hand to carry on hand over hand. Optionally
  turns the world with your wrist, with per-axis locks and a speed
  multiplier
- **Offset:** see and nudge where you've moved (10 cm steps or typed in),
  reset it, or use SteamVR's recenter
- **Recenter behaviour:** "Automatic" keeps your offset on headsets that
  recenter by themselves (Steam Frame and other inside-out headsets
  relocalising) and resets it elsewhere; or always keep / always reset
- **Snap and smooth turn** about your head or the playspace centre
  (bind them in SteamVR's controller bindings)
- **Fix floor:** lay a controller on the floor and press Fix floor (Index
  and Vive controllers' shapes are known). Undo puts back your room setup
  exactly as it was before the first fix
- **Auto-turn:** walk up to a wall and the world turns, so walking
  "forward" takes you along the wall. It turns the way that untwists your
  cable when you face the wall
- **Cable counter:** how many turns you've physically made
- **Profiles:** save offsets by name; optionally put the last one back at
  start
- **Coming from OpenVR Advanced Settings:** on first start, its grab,
  turn, recenter and auto-turn settings and saved offsets are brought over
  (it reads OVRAS's settings file, never changes it). If OVRAS still starts
  with SteamVR, RSPlayspace says so and can switch that off, so the two
  don't fight over the playspace
- **Updates by themselves:** a new version is downloaded, SHA-256 checked
  and installed in the background, and starts the next time SteamVR starts
  RSPlayspace (or right away with About › *Restart now*). It never restarts
  mid-session. Turn automatic installs off in About and it only tells you

Everything is in RSPlayspace's tab in the SteamVR dashboard.

## How it moves the playspace

While you move, the offset is shown through SteamVR's chaperone *working
copy* preview. Once you've been still for a moment it's saved into your
room setup, so SteamVR (its dashboard and laser included) sees the moved
room; on exit the room setup you had is put back, and a crash is
repaired at the next start. With no offset SteamVR owns the origin, as if
RSPlayspace weren't there. Fix floor writes your room setup's floor and
keeps a copy for Undo.

**Steam Frame:** the Frame keeps its own room setup and puts it back
right after any app changes it, so there moves stay a preview (nothing
is ever written) and Fix floor goes into your offset's height. SteamVR
places its dashboard from the real room setup, not the preview, so
while the dashboard is open your offset pauses and comes back when you
close it: otherwise the dashboard would open out of reach. Reported to
Valve as [openvr#1939](https://github.com/ValveSoftware/openvr/issues/1939).

Hand motion is measured in raw tracking space, which the offset doesn't
move, so moving the world can't feed back into the next frame. Frames
where tracking jumps more than 100 m are dropped. Zero poses SteamVR
hands back are checked (finite, a real rotation, within 40 km) before
they're used.

See [docs/DESIGN.md](docs/DESIGN.md) for details and
[docs/UPSTREAM_ISSUES.md](docs/UPSTREAM_ISSUES.md) for the OpenVR Advanced
Settings issues this design learns from.

## Privacy and security

- No telemetry. The only network use is the update check, and exactly
  this goes online:
  - one anonymous HTTPS GET to
    `api.github.com/repos/rsvr-apps/RSPlayspace/releases` at start and
    every 6 hours, to see which version is newest. It carries a generic
    `RSPlayspace` User-Agent and nothing about you, your PC or your
    playspace
  - when that finds a newer version, a download of the new
    `rsplayspace.exe` and its `.sha256` from this repository's GitHub
    releases (nowhere else), also anonymous. The exe is checked against
    the SHA-256 before it replaces the old one, and the new version is
    applied the next time RSPlayspace starts. Nothing is sent but the
    requests themselves
  - **Report a problem** and **Release page** open your browser; nothing
    is sent until you submit the issue yourself

  Turn automatic installs off in About › *Install updates automatically*
  (you're then only told, and install with a click), or turn the check off
  altogether with *Check at start and every 6 hours*. *Include test builds*
  starts on if you run a test build and off on a stable one. Local builds
  and the Steam build never check
- Settings and the log stay in `%APPDATA%\RSPlayspace`
- Never asks for administrator rights
- `unsafe` only at FFI boundaries; OpenVR vtable slots are pinned by
  compile-time asserts against Valve's official headers
- Settings are written atomically; a broken file is kept aside as
  `settings.toml.broken`, never silently overwritten

## Performance targets

| | Target | Measured |
|---|---|---|
| Cold start → ready in VR | < 1 s | 0.6–1.8 s in the logs (start → headset found) |
| Idle RAM | < 60 MB | ~98 MB working set: over target |
| Idle CPU | < 1 % | ~1 % of one core |
| GPU memory (dedicated) | | ~94 MB |
| Added latency while dragging | none | none (applied the same frame) |

Measured 2026-11-30, idle, SteamVR running (null headset driver), on a desktop with an RTX 5080; CPU is % of one core.

One small loop paced to the compositor's frames does the work. The
dashboard tab is only drawn while it's open, and only when something on it
changed.

## Building

Windows x64, Rust stable (edition 2021).

```sh
cargo build --release          # target/release/rsplayspace.exe
cargo test --workspace         # no headset or GPU needed; see docs/TESTING.md
target/debug/rsplayspace.exe --screenshot docs/store   # every tab, 1920×1080
```

Run it once with SteamVR running: it registers itself as a SteamVR overlay
app and starts with SteamVR from then on (change that in SteamVR ›
Settings › Startup / Shutdown).

## Layout

```
crates/
├── rsp-core/     playspace math, the engine (tested against a fake SteamVR), settings
├── rsp-openvr/   hand-rolled OpenVR bindings (shared with RSOverlay)
└── rsp-app/      the SteamVR loop, the dashboard tab (egui + wgpu), bindings, the updater
```

## License

MIT or Apache-2.0, at your option. RSPlayspace is a clean-room design: it
contains no code from OpenVR Advanced Settings (GPL-3.0).

Bundled third-party assets keep their own licences:

- Fonts: Inter, SIL Open Font License (`crates/rsp-app/fonts/`)
- Icons: [Tabler Icons](https://tabler.io/icons), MIT (`crates/rsp-app/icons/`)
