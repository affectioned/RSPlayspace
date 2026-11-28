# SteamVR bug report draft (Steam Frame, playspace moving)

Where to send it:
1. **Steam Community → SteamVR's discussions → Bug Reports.**
   Valve's usual place for SteamVR reports. Attach a **System Report** (SteamVR
   Settings › Developer › Create System Report; it includes the logs; check what's
   in it before posting publicly).
2. **https://github.com/ValveSoftware/openvr/issues**, since it's about how the
   `IVRChaperoneSetup` API behaves. Same text.
3. For anything Frame-specific: **Steam Support → Steam Frame**.

---

**Title:** Steam Frame: CommitWorkingCopy(Live) is undone within ~10 ms, and the dashboard ignores the working-set preview

**Setup:** SteamVR 2.18.4, Windows 11, Steam Frame (`deckard mp valve frame_hmd`), Frame controllers.

**What we do:** a playspace-moving overlay app (the same approach as OpenVR Advanced Settings' "Space Drag"):
`IVRChaperoneSetup::SetWorkingStandingZeroPoseToRawTrackingPose` (and the seated pose) + `ShowWorkingSetPreview()` while moving,
optionally `CommitWorkingCopy(EChaperoneConfigFile_Live)` once the user stops.

**Problem 1: commits to the live config don't stick on the Frame.**
After `CommitWorkingCopy(Live)` returns true, a `VREvent_StandingZeroPoseReset` arrives ~10 ms later
and the live standing zero pose (read via `RevertWorkingCopy` + `GetWorkingStandingZeroPoseToRawTrackingPose`)
is back to the Frame's own pose. On lighthouse headsets, the commit stays.

**Problem 2: zero-pose reset events every ~1.5 s.**
While a working-set preview is shown, `VREvent_StandingZeroPoseReset` keeps arriving with no user
recenter. Sometimes the live pose briefly becomes the previewed pose, then goes back.

**Problem 3: the dashboard ignores the preview.**
With a preview applied (e.g. the user raised by 0.8 m), opening the SteamVR dashboard places it
from the live room setup, not the previewed one: it appears out of reach and the laser can't hit it.
Our workaround is to hide the preview while the dashboard is open, which makes the world jump.

**Expected:** either commits to the live config persist on the Frame like on other headsets, or
the dashboard (placement and laser) follows the working-set preview, so playspace movers work
without a visible jump.

**Repro:**
1. Steam Frame, SteamVR 2.18.4, any app calling the APIs above (OpenVR Advanced Settings' Space Drag uses the preview path).
2. Move the playspace up ~0.8 m with the preview, then open the dashboard: it's out of reach.
3. `CommitWorkingCopy(Live)` with a moved standing zero pose, then read the live pose back 100 ms later: it's reverted.

Logs: SteamVR System Report attached. Timestamps of the events above: 2026-11-28 23:02:04–23:02:15 local.
