# OpenVR-AdvancedSettings (OVRAS) upstream issues relevant to RSPlayspace

Source: `OpenVR-Advanced-Settings/OpenVR-AdvancedSettings`, all 460 issues (open + closed) as of 2026-11-28, read-only via `gh`.
About 150 issues are relevant (listed below, grouped by feature). Summaries only, no code copied.

Base URL for links: `https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/N`

Background from the threads: OVRAS moves the playspace by rewriting the **universe origin** through the chaperone *working copy* (`ChaperoneSetup` working standing/seated zero pose, plus optionally the chaperone geometry so bounds follow), then committing or previewing it. Almost every "snap back", "can't recenter", or "bounds drift" bug comes from how and when that working copy gets committed, and from runtimes (WMR, Oculus, VD, Quest) and other apps (Space Calibrator, Room Setup, games' recenter) writing to the same state.

---

## 1. Space drag (grab-the-world, playspace mover, fling, gravity)

- **[#15](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/15)** Moving Play Space, is working? (closed). WMR user: offsets changed in the UI but nothing moved in-world. The suggested cause was a "standing only" tracking setup; switching to room-scale was the suggested fix.
  *Takeaway:* detect the tracking-space type (standing-only, seated, room-scale) and tell the user why motion isn't applied instead of failing silently.
- **[#70](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/70)** Reset combination for playspace on controllers (closed). Request for a controller bind to reset the offset, as in the old PlayspaceMover. It was added along with rebindable move and rotate.
  *Takeaway:* ship a "reset offsets" action from day one.
- **[#133](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/133)** Playspace resets after motion on Oculus Rift (closed, then regressed). Releasing the drag button snapped the user back to where they started, with leftover values in the offsets tab. Cause: OVRAS committed the chaperone working copy to disk when motion stopped, and some runtimes (Rift, WMR) reverted to the stored copy instead. It was fixed by reducing commits, then came back in 3.1 (#171).
  *Takeaway:* don't commit to disk on every drag release. Keep the live offset in the working copy or preview and persist only rarely and deliberately. Test on Oculus and WMR.
- **[#171](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/171)** #133 is back in 3.1 (closed). Same snap-back on Rift and WMR. An "Old-Style Motion" toggle was trialled. The real WMR workaround was to set WMR up for "all experiences" with the boundary on before SteamVR starts.
  *Takeaway:* WMR-like runtimes need a boundary-present universe. Document the requirement and detect missing bounds.
- **[#172](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/172)** space drag: can't move up/down, only rotate (closed). Binding confusion: the default drag bind was a *double-click* on the menu button, and the per-hand enable checkbox also had to be ticked.
  *Takeaway:* avoid double-press as a default bind and avoid hidden per-hand enable checkboxes. Make the active binding visible in the UI.
- **[#181](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/181)** Motion stops working, overlay frozen (closed). The UI thread locked up for minutes every 20 to 30 minutes, killing motion and PTT. The cause was never found and the problem went away in later versions.
  *Takeaway:* keep the motion loop off the UI thread, add stall watchdog logging, and never let UI or IPC block pose updates.
- **[#250](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/250)** Motion enable checkboxes only affect button binds, not stick (closed). Smooth turn ignored the space-turn per-hand enable checkbox, which confused users who wanted one switch per game.
  *Takeaway:* give every motion feature (drag, turn, smooth, snap) one clear master enable, plus per-game profiles.
- **[#253](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/253)** Playspace mover not working (closed). A SteamVR beta update broke space drag, and reverting to the stable SteamVR fixed it.
  *Takeaway:* SteamVR updates break this regularly. Log the SteamVR version and run self-tests against the beta branch.
- **[#300](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/300)** Movement broken in VRChat (Rift + 3 trackers) (closed). Drag stuttered between the game's position and the OVRAS target, then reverted. Fixed in 4.0.
  *Takeaway:* the "fighting" symptom means two writers to the universe origin. Detect it (the origin changes without us writing it) and back off.
- **[#344](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/344)** Resistance/Friction as part of gravity (closed, implemented). Friction makes flinging with gravity at 0 usable.
  *Takeaway:* if momentum or fling is offered, include friction or damping and a configurable cap.
- **[#364](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/364)** Tracker support for motion (open). Wants drag from Vive trackers (drag-step locomotion, treadmill). OVRAS only uses left/right hand roles. A proof of concept showed jitter on one axis and head-bob on Y.
  *Takeaway:* abstract the drag source as "any tracked device". Add per-axis locks and optional smoothing for tracker sources.
- **[#433](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/433)** Playspace mover / offsets not working (closed). Fixed by a "seated motion override", because motion was disabled when the universe was not room-scale. WebXR (Chrome) put the universe into "Unknown(2)" and blocked motion.
  *Takeaway:* don't hard-disable motion for non-room-scale or unknown universes. Allow it with a warning.
- **[#445](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/445)** Custom bindings no longer working (closed). The per-hand drag enable flags in the ini were false, so binds did nothing. It resolved after a few restarts.
  *Takeaway:* show live diagnostics ("left drag action: bound / pressed / feature disabled").
- **[#487](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/487)** Space Drag toggle control binding (closed, not done). Wants a bind to enable or disable drag per game (VRChat on, Boneworks off).
  *Takeaway:* offer a toggle-feature action and auto per-app enable.
- **[#488](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/488)** Playspace moves away from me (closed). **SteamVR 1.13** (which added a dashboard recenter button) changed how chaperone calls behave ("now behaves as documented"), so dragging pushed the playspace away. The workaround was to turn off "adjust chaperone", and the default was flipped.
  *Takeaway:* moving bounds along with the universe is fragile. Keep it as a separately tested option and verify the sign and frame conventions against each SteamVR version.
- **[#497](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/497)** SteamVR sometimes crashing when using space drag (open, Linux). The compositor goes defunct or segfaults. Also -203 on Windows 11 when the reset-offset bind is used.
  *Takeaway:* rate-limit and sanity-check origin writes (no NaN or huge values, no per-frame commits). See #676.
- **[#501](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/501)** Joystick/vector bindings for translation along axes (smooth Y for virtual crouch) (open). Wants stick-driven translation, mainly vertical, for seated play and tracking blind spots.
  *Takeaway:* support vector2 and vector1 actions that translate along a chosen axis, in addition to grab-drag.
- **[#533](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/533)** Limit space drag/gravity to a configurable box (open). Rec Room kicks users who travel too far from the playspace. The "Force Bounds" label was misleading. Related to #90.
  *Takeaway:* offer an optional max-offset clamp (per axis or radius) and name options clearly.
- **[#90](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/90)** Movement restrictions (closed). Same request: clamp offsets to stay within a game's allowed radius.
  *Takeaway:* same as #533.
- **[#556](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/556)** Space dragging doesn't work with the OpenXR runtime (closed). OpenXR apps reported tracking universe "Unknown(2)" and motion was blocked. A beta that allowed "unknown" universes partly fixed it. Snap turn still failed in War Thunder (OpenXR).
  *Takeaway:* treat OpenXR and unknown universes as first-class. The universe origin still works under OpenXR on SteamVR, so don't gate on the reported universe type.
- **[#561](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/561)** playspacemover not working with Index controllers on Quest 2 (closed). Hybrid controller and HMD setup. Drag worked only while held, not on press.
  *Takeaway:* test hybrid setups (Lighthouse controllers + inside-out HMD).
- **[#586](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/586)** Space Drag doesn't work after turning off Vive Trackers (open). Drag dies when all trackers turn off (Rift/Quest + trackers), or when a tracker was on before OVRAS started. Possibly base stations hibernating, or device-index caching.
  *Takeaway:* re-resolve controller device indices on every connect/disconnect/role-change event. Never cache indices.
- **[#589](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/589)** Playspace speed (closed). Wants faster or slower drag. Answered with the drag multiplier.
  *Takeaway:* include a drag multiplier (and per-axis multipliers).
- **[#602](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/602)** Space mover flickers rapidly and does not move (closed). The camera flicked between an extreme offset and the start point. The only known cause was Space Calibrator's "Paste chaperone bounds automatically when geometry resets".
  *Takeaway:* detect Space Calibrator auto-paste fighting and warn the user.
- **[#608](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/608)** Remember gravity and height toggle states (open). Gravity always defaults to off at startup.
  *Takeaway:* persist toggle states, or make persistence explicit per toggle.
- **[#609](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/609)** Momentum not reset with playspace reset (open, acknowledged). Reset keeps the fling velocity. Opening the dashboard pauses momentum and it resumes on close. Enabling gravity applies stored momentum.
  *Takeaway:* reset must zero velocity. Dashboard open should clear or freeze momentum explicitly, and toggling gravity should not inject stale velocity.
- **[#610](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/610)** Playspace mover limited to seated position when room scale (closed). A 5.5 change broke drag unless the user was near the center. Reverted. An "ignore boundary state" option was added but did not persist.
  *Takeaway:* don't gate motion on chaperone or boundary state. Any override options must persist.
- **[#631](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/631)** Playspace movement multiplier (open). Wants 1 m of real walking to become 2 m in-game (translation gain).
  *Takeaway:* candidate for a "walk gain" feature that offsets by k-1 times the HMD's horizontal delta.
- **[#636](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/636)** Scaling play space locomotion for roomscale (closed, won't do). Same as #631. Maintainer warned that the app is blind to game geometry.
  *Takeaway:* same as #631. Ship it opt-in with a warning.
- **[#643](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/643)** Space drag with trackers (foot "ice skating") (open).
  *Takeaway:* see #364.
- **[#672](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/672)** Space dragging in angles (closed, won't do). Wants drag snapped to axis-aligned directions (straight up, straight ahead).
  *Takeaway:* per-axis locks (already common) cover most of this. An optional "dominant axis" snap is cheap.
- **[#676](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/676)** Crashing when using space drag on SteamVR Linux (open). SteamVR 2.7.4 + ALVR: fails with -203 after repeated or long-distance drags.
  *Takeaway:* likely large or invalid offsets, or write frequency. Clamp, validate, and test long drags.
- **[#680](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/680)** Disable move/rotate on skeleton input (open). With VD hand tracking, gestures map to button presses and trigger drag/turn spuriously.
  *Takeaway:* suspend motion actions when the input source is hand tracking (skeletal, no controller), or offer an option to.
- **[#681](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/681)** Gravity: don't snap to floor (open). When below the floor with gravity on, wants an upward force instead of an instant snap.
  *Takeaway:* smooth floor recovery.
- **[#685](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/685)** Space Drag "spazzing" on Quest 2/3 (Steam Link/VD) + Windows 11 24H2 (closed). Violent jitter, teleporting and spinning. A beta fixed "at least one cause".
  *Takeaway:* drag must use a stable reference: grab-start controller pose in raw tracking space, not in the already-moved universe. Otherwise there is a feedback loop.
- **[#697](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/697)** Teleported back when moving up (Quest 3 Link) (closed). Snap back on release. The fix was turning off Space Calibrator's "auto paste chaperone bounds".
  *Takeaway:* Space Calibrator is the #1 external conflict. Detect it and warn.
- **[#690](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/690)** Directional offset control (open). An activation key plus 6 directional keys to nudge or continuously move along axes (WMR-style).
  *Takeaway:* discrete and continuous axis nudges as bindable actions.
- **[#713](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/713)** Spatiotemporal discontinuity detection and correction (open). Detect sudden HMD teleports (tracking jumps) and apply an inverse offset automatically, or prompt "undo".
  *Takeaway:* nice differentiator: a jump detector plus a one-tap "undo last jump", and a history of offsets.
- **[#617](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/617)** API for other apps (open). Wants OSC, pipe, or other IPC to reset drag on world load and to read the offset (for overlay apps to stay relative), even to set velocity (VRChat "pickup").
  *Takeaway:* expose offset state and reset over OSC or a local socket. RSOverlay itself could consume it.
- **[#587](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/587)** Toast when changing a setting via hotkey (open). Users accidentally toggle gravity or height and don't notice.
  *Takeaway:* brief in-HMD toast on any bound toggle.

## 2. Space turn / snap turn / smooth turn

- **[#65](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/65)** PlaySpace turning as an accessibility option (closed). The original snap/smooth turn spec: TurnLeft/TurnRight actions, snap angle, smooth rate.
  *Takeaway:* snap and smooth turn are core accessibility features for seated and limited-mobility users.
- **[#131](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/131)** Smooth turning and smooth locomotion (closed). Smooth turn was added later. Smooth locomotion was rejected over "cheating" concerns.
  *Takeaway:* consider stick locomotion as opt-in, and flag that games may detect it.
- **[#212](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/212)** Smooth rotation (closed). Same request. Implemented.
- **[#200](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/200)** Flip orientation by a configurable amount (closed). Wants ±90° permanent rotation buttons, not just a 180° flip. Snap turn covers the temporary case.
  *Takeaway:* distinguish a temporary turn (offset) from a permanent reorientation (written to the universe), with configurable steps.
- **[#210](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/210)** Room rotation causes changes in X and Z (closed). Rotation pivots around the HMD (needed for space turn and redirected walking), so X/Z change. Mixed-reality streamers wanted pure universe-centered rotation, and a "Universe-Centered Rotation" option was added.
  *Takeaway:* offer both pivot modes (HMD pivot for turning, origin pivot for alignment) and keep X/Z visibly consistent.
- **[#310](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/310)** Space turn using controller rotation (closed). The user thought it used HMD yaw. It already uses controller yaw. Requested comfort aids during turning: forced bounds or grid, and blur.
  *Takeaway:* make clear that space turn follows the grabbing controller's yaw. Optional bounds or grid while turning.
- **[#183](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/183)** Show chaperone while using space turn (closed, planned or implemented).
  *Takeaway:* "show bounds while dragging or turning" option.
- **[#395](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/395)** Smooth turn by time, not frame rate (open). Smooth turn speed scaled with frame rate (90°/s at 90 Hz), so reprojection or half-rate changed the speed.
  *Takeaway:* integrate all continuous motion with real dt (deg/s, m/s), never per frame.
- **[#500](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/500)** Better frame timing / frame-rate independent features (closed). Proposed splitting into vsync-locked work (chaperone/origin writes, drag) and fixed-time work. Closed after OpenVR added a frame-sync event.
  *Takeaway:* drive drag from vsync or WaitGetPoses-style timing with prediction. Everything else is time-based.
- **[#547](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/547)**, **[#573](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/573)**, **[#509](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/509)** Bind rotate or snap turn to keyboard or joystick (closed). Flight and tank sim users (War Thunder, IL-2) need "look back" or snap turn from keyboard or HOTAS, because their hands aren't on VR controllers. Never implemented (input lives in SteamVR Input only).
  *Takeaway:* accept global keyboard hotkeys and DirectInput/XInput buttons for turn, reset, and profile switch. Sim users want this badly.
- **[#641](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/641)** Help for VR air combat simmers (closed). Wants amplified head yaw (45° real becomes 180° virtual) to check six. Pointed to snap turn.
  *Takeaway:* a "rotation gain" mode (yaw multiplier around the HMD) would serve sim pilots. See #424.
- **[#644](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/644)**, **[#645](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/645)**, **[#646](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/646)** How to bind snap turn 15°/30° to a thumbstick (closed). Users completely lost in the SteamVR binding UI (legacy vs action bindings, picking the OVRAS app vs the game).
  *Takeaway:* ship good default bindings per controller and an in-app "bind this" guide, or in-app binding capture. The SteamVR binding UI is the single biggest usability barrier.
- **[#414](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/414)** / **[#418](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/418)** Offset profiles invisible / ghost values (closed). After the 5.0 settings migration, profile names didn't render.
  *Takeaway:* versioned settings with migration. Never silently drop user profiles.
- **[#525](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/525)** Space Turn option missing from Motion settings (closed). It had moved to a new Rotation tab.
  *Takeaway:* UI moves confuse users. Keep a stable IA (Motion vs Rotation was the chosen split, see #372).
- **[#372](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/372)** Motion tab UI adjustment (closed). Decision to split into Motion (drag, height, gravity, friction) and Rotation (space, snap, smooth, auto turn). Keep the convenience buttons (snap angle presets, gravity presets).
  *Takeaway:* good IA template for RSPlayspace.
- **[#388](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/388)** / **[#111](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/111)** Action set organization (closed). Group actions into sets (motion, system). Hide internal actions with a "hidden" usage action set.
  *Takeaway:* design the action manifest carefully from the start. Renaming actions later resets everyone's bindings.

## 3. Playspace offsets (X/Y/Z, rotation, height, profiles)

- **[#31](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/31)** Reset rotation applies an un-applied rotation value (closed). UI state and applied state got out of sync.
  *Takeaway:* a single source of truth for the applied offset, and pending edits kept separate.
- **[#60](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/60)** PlaySpace height/offset toggle (closed). Height toggle introduced.
- **[#249](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/249)** Can't set height change off (closed). Users confused "on" (currently offset) with "feature enabled". Bound buttons also pass through to the game.
  *Takeaway:* separate "feature enabled" from "currently active" in the UI. Explain that SteamVR binds don't consume input.
- **[#155](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/155)** Unable to map motion settings via Steam Input (closed). A disabled user, using height toggle as push-to-crouch, was binding in the game's binding page instead of OVRAS's.
  *Takeaway:* deep-link to the app's own binding page (localhost:8998 controllerbinding for our app key).
- **[#336](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/336)** Where did the height offset go? (closed). Moved to the Motion tab. The slider was removed in favor of text input.
  *Takeaway:* height offset for seated or short users is a top use case. Keep it prominent.
- **[#339](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/339)** Universal artificial crouch/reach (open). Wants analog stick-controlled height, as in Boneworks.
  *Takeaway:* see #501. Analog Y offset on a stick.
- **[#296](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/296)** Z-scale for short people (closed). Wants vertical head-movement amplification (Cybershoes "z-scale") so a seated or short user can reach both floor and high shelves.
  *Takeaway:* a "vertical gain" (Y offset = k times the HMD height delta from a reference) is feasible via the origin. Consider it.
- **[#149](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/149)** Offset profiles (closed, implemented). Save and load position and rotation presets (MR camera angles).
- **[#365](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/365)** Hotkeys to switch offset profiles (open). Desktop keyboard hotkeys or command line to change profiles (e.g. Fallout 4 power armor height).
  *Takeaway:* global hotkeys, CLI, and an IPC hook for profile switching.
- **[#453](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/453)** Bind offset profiles to game (closed). Auto-switch the profile on app launch (VRChat FBT).
  *Takeaway:* per-app auto profiles (we already have app-change detection in RSOverlay).
- **[#598](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/598)** Playspace profiles and/or 0.10 steps (open). Height steps of 0.5 too coarse (CatWalk treadmill is +0.2 m). Wants desktop editing.
  *Takeaway:* fine steps (1 cm), direct numeric entry, and editable from a desktop window.
- **[#611](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/611)** Command line option to adjust offsets (open). Additive or absolute x, y, z, rotation from the CLI.
  *Takeaway:* CLI and IPC: set, add, reset, load-profile.
- **[#227](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/227)** Offsets not saving (closed, duplicate of #225). On WMR, a saved profile only applied after a nudge-and-reset dance.
  *Takeaway:* verify the applied state after loading a profile, and retry.
- **[#192](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/192)** "Apply offsets as center" doesn't adjust chaperone bounds (closed, fixed in 4.0). After baking the offset into the center, a SteamVR restart moved the chaperone to the offset and left the user behind, so Room Setup had to be rerun. Asked for snapshot and restore.
  *Takeaway:* baking into the universe must move geometry consistently. Always keep a backup snapshot of the original chaperone (`chaperone_info.vrchap`) and a one-click restore.
- **[#493](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/493)** Height not adjusting as of 5.2.1 (closed). The height update was tied to the "adjust chaperone" code path.
  *Takeaway:* don't couple origin movement to bounds movement in code.
- **[#529](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/529)** Offsets not adjusting chaperone since 5.2.1 (Quest via VD, Rift S) (closed). Imported Oculus or VD bounds are offset. Users used OVRAS offsets to align them. After the SteamVR change, XYZ flickered and snapped back and only rotation worked. The workaround was 5.2.0 plus Space Cal copy and paste.
  *Takeaway:* "align imported bounds to my room" is its own use case, distinct from moving the player. Treat it as a permanent geometry edit with explicit commit.
- **[#566](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/566)** Offsetting/resetting the play area rectangle (WMR) (closed, not supported).
  *Takeaway:* optional play-area rectangle editing (`SetWorkingPlayAreaSize`) is a small gap to fill.
- **[#690](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/690)** see section 1.

## 4. Fix floor / floor height / recenter / seated

- **[#81](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/81)** Fix Floor only works with Vive wands (closed). Needed Knuckles and generic controller support.
  *Takeaway:* fix floor must use a per-controller-model tip offset, or ask the user to place the controller and use its lowest point. Support Touch, Index, and others.
- **[#132](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/132)** Floor fix: magic numbers not applied (closed). A logic bug meant the controller-height compensation wasn't applied.
  *Takeaway:* unit-test the floor math per controller type.
- **[#140](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/140)** Floor fix "Undo" slides the chaperone (closed). Each undo shifted the center and chaperone further (the chaperone ended up outside the window). Fixed in 3.0.1.
  *Takeaway:* undo restores an exact snapshot, never re-applies an inverse delta.
- **[#225](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/225)** Fix floor not working in WMR; universes not syncing (closed). The height was fixed, then reverted. It only stuck after pressing reset in offsets. Standing and seated universes weren't updated together.
  *Takeaway:* when writing the origin, update both the standing and seated zero poses consistently, then commit and verify.
- **[#242](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/242)** Fix floor doesn't work after 3.2 (Quest via RiftCat) (closed). The extra offsets reset added for WMR broke it on RiftCat. Offsets did nothing.
  *Takeaway:* streaming runtimes (RiftCat, ALVR, VD) behave differently. Test fix floor on them.
- **[#251](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/251)** Save floor fix for next sessions (closed, duplicate of #242).
  *Takeaway:* persist the floor correction and re-apply it at startup (streaming runtimes reset it).
- **[#145](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/145)** Motion breaks in-game recenter keybind (closed). With OVRAS 3.x, game recenter (Project Cars 2, iRacing, Elite F12, Bigscreen) stopped working, because OVRAS held the chaperone/universe and overrode the game's seated zero reset. OVRAS then folded seated recenter into its own offsets ("Seated Recenter"). The final root cause was described as "a bug on Valve's end", fixed in 4.0.1.
  *Takeaway:* **never block the game's or SteamVR's own recenter**. Listen for the seated-zero-reset event and rebase on top of it, rather than reasserting old state.
- **[#147](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/147)** Prevents third-party chaperone editing and seated reset (closed). ChaperoneTweak edits got cancelled, because OVRAS handled the chaperone "in absolute terms" and overwrote external changes.
  *Takeaway:* treat external edits as the new base when our offset is zero, or detect and re-base. Don't overwrite silently.
- **[#162](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/162)** Reset headset not working in DCS, PC1, PC2 (closed, fixed in 3.1).
- **[#170](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/170)** Motion causes issues with WMR and seated experiences (closed). Recenter jumped back after a split second and Y tracking was lost. The workaround was WMR "all experiences" with the boundary on at SteamVR start. A catch-all for workingset-preview issues. Also Pimax seated apps. Fixed via PR #298.
  *Takeaway:* the "preview working copy" approach breaks seated apps. Prefer minimal-touch origin writes and test seated apps (iRacing, Elite, DCS, DeoVR) explicitly.
- **[#269](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/269)**, **[#283](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/283)**, **[#290](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/290)** WMR / Revive DiRT Rally won't recenter while OVRAS runs (closed, duplicates of #170).
  *Takeaway:* same as #170. Installing the app alone must not change behavior when no offset is active (be a no-op at zero).
- **[#635](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/635)** OVRAS 5.7.3 breaks recentering with SteamVR 1.26 (closed). SteamVR merged seated and standing recenter. With OVRAS loaded (WMR with bounds, Quest Link), the dashboard recenter did nothing.
  *Takeaway:* handle SteamVR's unified recenter: on the recenter event, accept the new origin and re-apply only our relative offset.
- **[#359](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/359)** Recenter Playspace should also set orientation from the controller's facing (open).
  *Takeaway:* "recenter here, facing controller direction".
- **[#491](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/491)** Center marker in seated mode zeroes at HMD, not floor (closed).
  *Takeaway:* handle the seated universe's Y=head convention in visuals.
- **[#164](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/164)** Rotate slider disabled when "sitting" (closed). OVRAS kept switching to seated and disabled controls. Fixed in 3.1.
  *Takeaway:* don't disable controls based on the universe the game picked.
- **[#163](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/163)** Rotating the playspace pushes the menus out of view (closed, fixed with a dashboard-follow option).
  *Takeaway:* keep our own overlays (and ideally the dashboard) attached relative to the user after an offset change. Relevant for RSOverlay.
- **[#545](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/545)** Tracking Universe: Unknown(2) (MSFS 2020, War Thunder, After the Fall) (closed). Motion was locked for unknown universes, and the lock was later removed.
  *Takeaway:* see #556.
- **[#713](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/713)** see section 1 (tracking-jump correction).

## 5. Quest / Virtual Desktop / SLAM / Pico / Steam Frame / WMR / hybrid

- **[#209](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/209)** Common issues docs (Quest ALVR) (closed). The dashboard was blank on a multi-GPU setup (force GPU). Docs added: WMR "all experiences", standing-only vs room-scale.
  *Takeaway:* a troubleshooting doc for runtime quirks is as important as code.
- **[#421](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/421)** Chaperone with Quest Link + Guardian Boundary Editor (closed). Bounds showed as a big circle. Fixed in 5.0.2.
- **[#426](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/426)** / **[#557](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/557)** Hybrid setups (WMR/Quest + Index controllers) and chaperone (closed). VD's play area took over when the Index controllers came on. Space Calibrator and OVRAS fought over bounds. OVRAS is "fairly aggressive" in holding the working copy.
  *Takeaway:* hybrid (Space Cal) users are a core audience. Be non-aggressive: never re-assert chaperone geometry unless the user asked for it.
- **[#450](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/450)** Chaperone profiles constantly reset/break on WMR (+Quest) (closed). Profiles loaded once, then put the user in the floor or turned the geometry into a triangle after a SteamVR restart. WMR apparently returns undefined values. Settings-save bugs too.
  *Takeaway:* validate geometry read back from the runtime (NaN, degenerate). Never save garbage into profiles.
- **[#526](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/526)** flip/flop direction WMR (open). The playspace is sometimes rotated 180° in certain setups.
  *Takeaway:* a "set forward = where I'm facing" action fixes arbitrary runtime yaw.
- **[#363](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/363)** Rotation not committing in all universes for WMR (closed). WMR orients toward the monitor. The profile got reset several times per game launch. WMR's own boundary isn't the SteamVR chaperone.
  *Takeaway:* re-apply the persistent orientation fix on runtime resets. Distinguish runtime-provided boundaries from SteamVR chaperone.
- **[#540](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/540)** Center marker turn indicator ignores orientation adjustment (open). On WMR users always apply an orientation fix, which renders the turn indicator useless.
  *Takeaway:* the turn counter's rest heading must follow the user's chosen forward.
- **[#555](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/555)** Quest 2: Index controllers shift after HMD sleep (closed, not OVRAS). SLAM origin drift after sleep breaks the Space Cal alignment.
  *Takeaway:* SLAM recenter and sleep drift is common. A quick "re-align" or jump-undo tool helps (#713).
- **[#558](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/558)** Play space works with Link but not with Virtual Desktop (open). The suggested fix was "ignore boundary state".
  *Takeaway:* VD reports boundary state differently. Don't gate on it.
- **[#685](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/685)** / **[#697](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/697)** Quest drag jitter and snap-back (see section 1).
- **[#710](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/710)** Steam Frame native support (closed). On Steam Frame (SteamOS, Windows build via Proton/FEX) OVRAS was slow to start and the UI Y axis was inverted (laser input upside down). The maintainer planned an alpha native build.
  *Takeaway:* Steam Frame / SteamOS arm64 is a coming target. Verify overlay input UV orientation and native Linux builds.
- **[#170](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/170)**, **[#225](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/225)**, **[#635](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/635)** WMR (see section 4).

## 6. Chaperone / bounds following the playspace; Room Setup interaction

- **[#141](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/141)** Space turn teleports the chaperone 100 m away; proximity warnings stop (closed). The chaperone file got corrupted and the user had to delete `chaperone_info.vrchap` and rerun Room Setup. Fixed in 3.0.1.
  *Takeaway:* keep the original chaperone backed up and offer a "restore original chaperone" button. Never write accumulated geometry into the persistent file.
- **[#148](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/148)** Keep having to run Room Setup; proximity warnings broken (closed). 3.0.x blocked Room Setup from applying. Warnings use the live chaperone data, so offsets break them.
  *Takeaway:* **never block Room Setup**. Detect a Room Setup or `vrchap` change and adopt it as the new base.
- **[#152](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/152)** Chaperone warnings don't work with motion (closed). Warning bounds use the true universe center. Partly fixed: they move with motion, but reset didn't move them back.
  *Takeaway:* if bounds follow, they must follow on every path (drag, turn, reset, profile load).
- **[#180](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/180)**, **[#377](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/377)**, **[#452](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/452)** Center marker / floor bounds don't follow space move or turn (closed). Fixed with an OVRAS-drawn center-marker overlay. The SteamVR play-area rectangle intentionally is not moved. #452 was the marker orbiting because of the wrong variable (pivot bug).
  *Takeaway:* draw our own real-room markers (center, bounds) as overlays in raw tracking space instead of mutating SteamVR geometry.
- **[#192](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/192)** see section 3.
- **[#327](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/327)** ChaperoneTweak edits revert on restart (closed). The user needed the "Allow External App Chaperone Edits (Danger)" option, which only works at zero offset.
  *Takeaway:* external chaperone edits should just work. Re-base when we're at zero.
- **[#420](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/420)** Chaperone config too aggressive holding "preview" state (closed). After a SteamVR restart, OVRAS reverted a fresh Room Setup to an old cached config (head in floor) via "automatic crash recovery". "Revert all changes for this session" also broke it.
  *Takeaway:* crash recovery must compare timestamps or hashes with the current `vrchap`. Never restore over a newer Room Setup.
- **[#529](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/529)** see section 3.
- **[#591](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/591)** Chaperone geometry doesn't load automatically; Room Setup prompts (Reverb G2) (closed). Added auto-apply of a profile at startup in 5.5.0.
- **[#490](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/490)** Auto-load chaperone with "force native chaperone" (open).
- **[#600](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/600)** Close Room Setup automatically after auto-applying the chaperone (open). Maintainer wary of touching other processes.
  *Takeaway:* for WMR and other runtimes without a native chaperone, auto-apply the saved geometry early. Closing Room Setup is a nice extra but risky.
- **[#629](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/629)** Bounds don't follow HMD when playspacing (closed). A SteamVR beta regressed bounds-follow, and a split build was considered.
  *Takeaway:* bounds-follow depends on SteamVR internals. Detect it per version and have a fallback (our own bounds overlay).
- **[#189](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/189)** Forced chaperone fades after 2 to 5 s (closed). SteamVR behaviour. With redirected walking "the game thinks you have a really big playspace". Mentions Pavlov possibly rejecting it (anti-cheat).
  *Takeaway:* our own bounds overlay avoids SteamVR fade limits.
- **[#477](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/477)** Proximity warnings stop once far past the boundary (open).
  *Takeaway:* if we render our own warnings, keep warning when outside.
- **[#616](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/616)** Fade boundaries when below a height (seated) (closed).
- **[#373](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/373)** Per-game chaperone settings (open).
- **[#406](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/406)** Chaperone profile geometry doesn't apply on wireless setups (closed, fixed in #422).
- **[#446](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/446)** Force SteamVR chaperone walls visible for WMR (closed, 5.1.1 "force native chaperone"). The user noted offset presets fix WMR's random playspace rotation.
- **[#454](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/454)** / **[#471](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/471)** / **[#474](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/474)** Toggle states not synced with external changes (closed).
  *Takeaway:* subscribe to SteamVR settings-changed events, don't cache.

## 7. Auto turn / redirected walking / vestibular motion / turn counter / cable untangle

- **[#195](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/195)** Space turn when looking left/right past a threshold (open). HMD-yaw-triggered smooth turn with start and stop thresholds and speed ramp, for seated users.
  *Takeaway:* a "look-to-turn" seated mode is a cheap win.
- **[#368](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/368)** Infinite Walk, i.e. auto-turn (closed, merged as Auto-Turn). Contributor feilen. Near a chaperone wall, snap or smooth rotate so the forward direction runs along the longest free wall. Refined to use the nearest wall's corners: closest angle mid-wall, turn away from the corner near corners. Concave playspaces are hard.
  *Takeaway:* use corner-aware logic and handle concave polygons (inside/outside test, not just nearest segment).
- **[#402](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/402)** Angles >180° (concave corners) don't work with auto-turn (open). There is no inside or outside, only points. Proposed an activation boundary inset inside the polygon.
  *Takeaway:* use a proper polygon with inward normals and an inset activation polygon.
- **[#411](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/411)** Redirected walking not working (closed, fixed by #413). Continuous redirection switched directions and gained no space. Rotation was chosen from the nearest wall the user walked toward.
  *Takeaway:* continuous redirection needs hysteresis and a consistent steering target (e.g. steer-to-center or steer-to-orbit), not a per-frame nearest-wall flip.
- **[#425](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/425)** Rename redirected walking features (closed). Naming settled as Auto-turn (discrete RDW), Vestibular Motion (continuous RDW), Space-turn (manual RDW). Users were confused about which gives infinite walking.
  *Takeaway:* clear names and one-line descriptions. Ideally an "infinite walk" preset that picks sensible settings.
- **[#424](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/424)** Rotation ratcheting / rotation gain away from the closest wall (open). Turn faster when turning away from the wall (the "rotation gain" literature). "View Ratcheting" was later implemented.
- **[#614](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/614)** View ratcheting doesn't work when started mid-session (closed).
  *Takeaway:* features must initialize from the current state whenever enabled, not only at startup.
- **[#604](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/604)** Redirected walking using chest/hip tracker yaw for space turn (open). A controller held to the chest plus space turn while walking in circles gives near-perfect infinite walk. Wants a tracker as the space-turn source. Auto-turn was hard to set up and jarring.
  *Takeaway:* allow "space turn source = any device (chest/hip tracker)" as a toggle-on hands-free mode.
- **[#651](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/651)** Auto-turn: configurable wall angle (open). Gets stuck near walls and corners. Wants a configurable target angle (e.g. 45°) instead of fixed parallel. Vestibular and ratcheting made the user sick.
  *Takeaway:* expose the target angle and steer toward open space (largest free distance).
- **[#674](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/674)** Continuous auto-turn for cable detangling (open). On a KAT Walk treadmill the cable twists. Wants continuous redirection proportional to the accumulated turn count, ignoring walls.
  *Takeaway:* cable untangle mode = continuous yaw gain driven by the turn counter. Easy and valuable.
- **[#516](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/516)** Autoturn: checkbox to enable or disable detangling (open).
  *Takeaway:* make detangle independent of wall-avoidance.
- **[#481](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/481)** More accurate HMD rotations tracking (closed). The turn counter drifted 2.7 turns over 3.5 h from accumulated per-frame error. Suggested auto-reset when facing the start direction with less than 0.5 turns.
  *Takeaway:* compute the turn count from the unwrapped yaw of real HMD poses (raw tracking space, not universe-relative) with proper ±180° unwrapping each sample. Never accumulate deltas from a moving universe.
- **[#540](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/540)** see section 5.
- **[#337](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/337)** Universal comfort mode (vignette overlay) (open).
  *Takeaway:* an optional vignette during our own artificial motion (drag, turn, auto-turn) is feasible as an overlay.
- **[#671](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/671)** Room Walker locomotion (walk forward and back IRL, always forward in game) (open).
  *Takeaway:* niche. It's a form of redirection plus translation gain.

## 8. Bindings and input reliability (cross-cutting)

- **[#172](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/172)** Default drag bind = double-click menu (see section 1).
- **[#561](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/561)** Drag only works while held, not on press (see section 1).
- **[#523](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/523)** Bindings do nothing in VRChat (FBT) (closed). Trackers set to "held in hand" stole the hand role. Power on the HMD before the trackers.
  *Takeaway:* warn when trackers use the held-in-hand role.
- **[#652](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/652)** Bindings only work in the Steam version when auto-started (open). The GitHub build auto-launched by SteamVR gets no input. Manual launch works. Probably app key and manifest registration.
  *Takeaway:* make sure the action manifest is registered and the app key matches for both launch paths. Self-test "actions received" at startup.
- **[#655](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/655)** Personal bindings often reset to defaults (open). About weekly, for years, the bindings revert to "OVRAS Knuckles Default". Blamed on Valve. Possibly a race at SteamVR startup for auto-launched overlays.
  *Takeaway:* detect the active binding being the default after the user had customized it, and notify. Delay action-manifest load until SteamVR is steady.
- **[#680](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/680)** Skeleton / hand-tracking false triggers (see section 1).
- **[#509](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/509)**, **[#547](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/547)**, **[#573](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/573)** Keyboard and joystick binds (see section 2).

## 9. Explicitly infeasible via the universe origin (scope guard)

The maintainers rejected all of these because they need a driver. The universe origin only gives translation plus yaw, and SteamVR uses the HMD IMU for pitch and roll.
- **[#197](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/197)** Disable axes / motion cancellation of pitch. **[#191](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/191)** Motion cancellation (motion sims): use OpenVR-InputEmulator / OVRMC. **[#278](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/278)** Space flip (lying down, walk on walls). **[#292](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/292)**, **[#522](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/522)**, **[#615](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/615)** Pitch rotation for lying-down play. **[#439](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/439)** HMD pitch offset (reclined). **[#538](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/538)** World pitch/roll level fix. **[#248](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/248)**, **[#302](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/302)**, **[#335](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/335)**, **[#504](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/504)**, **[#519](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/519)**, **[#552](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/552)**, **[#572](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/572)**, **[#588](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/588)** Per-device offsets, controller angle offsets, freezing trackers, suspend tracking. **[#483](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/483)** Fake full body.
  *Takeaway:* lying-down pitch and per-device offsets are the most-requested missing features (at least 8 issues). Either state clearly that they're out of scope, or plan a separate optional driver component later. Don't promise them from the overlay-only architecture.
- **[#489](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/489)** World scale (open). SteamVR 1.23.7 exposed world-scale keys, so it is now feasible via settings. **[#687](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/687)** World scale above 1000% (open).
  *Takeaway:* world scale through SteamVR settings is a cheap, related addition.

## 10. Conflicts with other apps (summary)

- **Space Calibrator / OpenVR Space Calibrator**: #426, #557, #602, #697, #529. Its "auto-paste chaperone bounds on geometry reset" option causes snap-back and flicker.
- **ChaperoneTweak / external chaperone editors**: #147, #327, so OVRAS added an "Allow external edits (Danger)" toggle.
- **Games' own recenter**: Elite, iRacing, PC2, DCS, Bigscreen, DiRT/Revive (#145, #162, #170, #269, #290).
- **SteamVR Room Setup**: #148, #420, #591, #600.
- **SteamVR updates**: 1.7.8 universe 1 km clamp (#280), 1.13 recenter (#488), betas (#253, #629), 1.26 unified recenter (#635), 2.7.x Linux -203 (#676).
- **Runtimes**: WMR (#170, #225, #363, #450, #526), Oculus (#133, #171), VD/Quest (#529, #558, #685), RiftCat/ALVR (#242, #676), OpenXR apps / unknown universe (#545, #556), WebXR (#433), Steam Frame (#710).
- **[#280](https://github.com/OpenVR-Advanced-Settings/OpenVR-AdvancedSettings/issues/280)** Handle SteamVR universe-center max-distance clamp (closed). SteamVR 1.7.8 clamps the universe offset at about 1 km, after which the chaperone carries on without the user. The proposal was to auto-reset on hitting it.
  *Takeaway:* track the accumulated offset and handle the clamp: re-base, warn, or auto-reset. This matters for redirected walking and long drags.

---

## Prioritised lessons / requests for RSPlayspace (top 15)

1. **Don't fight other writers of the universe or chaperone.** Snap-back, flicker and "teleported back" (#133, #171, #300, #602, #685, #697) come from committing the working copy at the wrong time, or from Space Calibrator auto-paste fighting OVRAS. Keep a relative offset over a base pose. Detect external changes (origin or geometry changed without us) and re-base. Warn about Space Cal auto-paste.
2. **Never block recenter or Room Setup.** Game recenter (Elite, iRacing, DCS), SteamVR's unified recenter (1.26) and Room Setup broke repeatedly (#145, #148, #170, #269, #635, #420). On a recenter or `vrchap` change, adopt the new base and re-apply only our delta. At zero offset, behave as if not installed.
3. **Back up and restore the original chaperone.** Always snapshot `chaperone_info.vrchap` and the standing/seated zero poses before the first write. Offer one-click restore. Undo restores snapshots and never re-applies inverse deltas (#140, #141, #192, #420).
4. **Decouple "move player" from "move bounds".** Bounds-follow broke with SteamVR 1.13 and later betas (#488, #493, #629). Make it optional, and draw our own center marker and bounds overlay in raw tracking space (#180, #377, #452, #189).
5. **Don't gate motion on universe type or boundary state.** Unknown(2) / OpenXR / WebXR, standing-only, seated, VD boundary state all disabled features (#15, #433, #545, #556, #558, #610). Allow with a warning. Persist any overrides.
6. **Use a stable drag reference and time-based integration.** Use the grab-start pose in raw tracking space to avoid feedback jitter (#685). Integrate smooth turn, momentum and auto-turn in real dt, not per frame (#395, #500). Use vsync-aligned updates for drag.
7. **Sanitize and clamp origin writes.** Validate NaN or degenerate geometry from runtimes (#450). Rate-limit writes. Handle SteamVR's ~1 km universe clamp (#280). Offer an optional max-offset box for games that kick (#90, #533). Avoid the -203 crashes (#497, #676).
8. **Momentum must be resettable.** Reset zeroes velocity. Dashboard open or close and gravity toggle must not inject stale velocity (#609). Include friction (#344) and smooth floor recovery (#681). Persist the gravity and height toggles (#608).
9. **Bindings are the top usability problem.** No double-press defaults (#172). Good per-controller defaults. Deep-link to our own binding page (#155). Live action diagnostics (#445). Detect reverted bindings (#655) and broken auto-start registration (#652). Pause on hand-tracking skeletal input (#680). Warn about trackers in the held-in-hand role (#523).
10. **Non-controller input.** Global keyboard hotkeys and joystick/HOTAS buttons for snap turn, look-back, reset and profile switch (#509, #547, #573, #365). CLI and OSC/IPC for set, add, reset and load-profile (#611, #617). Toast on every bound toggle (#587).
11. **Offset profiles done right.** Fine steps and numeric entry (#598). Per-app auto-switch (#453). Versioned settings migration (#414, #418). Pending vs applied state separated (#31). Verify after apply (#227).
12. **Floor fix across all controllers and runtimes.** Per-model tip offsets (#81, #132). Update the standing and seated universes consistently and verify (#225, #242). Persist and re-apply each session for streaming runtimes (#251). "Recenter here facing controller direction" (#359), and a "set forward" action for WMR's random yaw (#526, #363).
13. **Accurate turn counter and cable untangle.** Count turns from unwrapped raw HMD yaw, not accumulated deltas (#481). The rest heading follows the user's forward (#540). A continuous untangle mode driven by the turn count, independent of walls (#674, #516).
14. **Auto-turn / RDW geometry.** Use a polygon with inward normals, an inset activation zone, concave-corner handling (#402, #368), hysteresis (#411), a configurable target angle (#651), and initialize mid-session (#614). Clear names and an "infinite walk" preset (#425). Optional tracker-driven space turn (chest/hip) (#604), look-to-turn for seated users (#195), and rotation gain for sim pilots (#424, #641).
15. **Device-agnostic sources and the scope guard.** Re-resolve device indices on connect and role events (#586). Allow trackers as drag and turn sources (#364, #643, #604). Add axis or vector translation for analog crouch (#501, #339, #296) and translation gain (#631). Say clearly that pitch/roll, lying-down rotation and per-device offsets need a driver (#197, #278, #292, #439, #538, #615). World scale via SteamVR settings is feasible (#489).
