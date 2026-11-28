# RSPlayspace

Move, turn and level your SteamVR playspace. A small, standalone overlay
app from the RSOverlay family, written in Rust.

> Private work in progress. Steam release planned.

![Move: grab the world, nudge the offset, choose what a recenter does](docs/store/dashboard-move.png)

| | |
|---|---|
| ![Turn: snap and smooth turn, cable counter](docs/store/dashboard-turn.png) | ![Auto-turn: walk up to a wall and the world turns](docs/store/dashboard-autoturn.png) |
| ![Fix floor with undo](docs/store/dashboard-floor.png) | ![Profiles: saved offsets, coming from OpenVR Advanced Settings](docs/store/dashboard-profiles.png) |

<sub>Everything at a glance: [overview.png](docs/store/overview.png). Real UI
renders with demo values; see [docs/store](docs/store/README.md).</sub>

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

Everything is in RSPlayspace's tab in the SteamVR dashboard.

## How it moves the playspace

The offset is shown through SteamVR's chaperone *working copy* preview
and is never committed while you move. If RSPlayspace closes or crashes,
SteamVR still has your room setup untouched; on start and exit the
working copy is reverted. With no offset the preview is off, so SteamVR
owns the origin, as if RSPlayspace weren't there. Only Fix floor writes
to your room setup, and it keeps a copy for Undo.

Hand motion is measured in raw tracking space, which the offset doesn't
move, so moving the world can't feed back into the next frame. Frames
where tracking jumps more than 100 m are dropped. Zero poses SteamVR
hands back are checked (finite, a real rotation, within 40 km) before
they're used.

See [docs/DESIGN.md](docs/DESIGN.md) for details and
[docs/UPSTREAM_ISSUES.md](docs/UPSTREAM_ISSUES.md) for the OpenVR Advanced
Settings issues this design learns from.

## Privacy and security

- No telemetry and no network access: RSPlayspace never goes online
- Settings and the log stay in `%APPDATA%\RSPlayspace`
- Never asks for administrator rights
- `unsafe` only at FFI boundaries; OpenVR vtable slots are pinned by
  compile-time asserts against Valve's official headers
- Settings are written atomically; a broken file is kept aside as
  `settings.toml.broken`, never silently overwritten

## Performance targets

| | Target |
|---|---|
| Cold start → ready in VR | < 1 s |
| Idle RAM | < 60 MB |
| Idle CPU | < 1 % |
| Added latency while dragging | none (applied the same frame) |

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
└── rsp-app/      the SteamVR loop, the dashboard tab (egui + wgpu), bindings
```

## License

MIT or Apache-2.0, at your option. RSPlayspace is a clean-room design: it
contains no code from OpenVR Advanced Settings (GPL-3.0).

Bundled third-party assets keep their own licences:

- Fonts: Inter, SIL Open Font License (`crates/rsp-app/fonts/`)
- Icons: [Tabler Icons](https://tabler.io/icons), MIT (`crates/rsp-app/icons/`)
