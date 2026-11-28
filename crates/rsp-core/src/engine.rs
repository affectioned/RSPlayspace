//! The playspace engine: one [`Engine::tick`] per SteamVR frame turns
//! controller input into an [`Offset`] and hands it to SteamVR.
//!
//! How the offset reaches SteamVR:
//! - It only ever goes into the chaperone *working copy*, shown with the
//!   working-set preview. Nothing is committed while you move, so if the
//!   app dies, the room setup is untouched; on start and exit the working
//!   copy is reverted.
//! - A zero offset hides the preview, so SteamVR owns the origin again.
//! - Only Fix floor commits (it's a correction to the room setup).
//!
//! Hand motion is read in *raw* tracking space, which the offset doesn't
//! move, so applying an offset can't feed back into the next frame.
//!
//! SteamVR is behind [`Runtime`], so the rules are tested against a fake.

use crate::autoturn::{walls_from_quads, AutoTurn, Twist, Wall};
use crate::settings::{OnRecenter, Pivot, Settings};
use crate::space::{self, valid_zero_pose, yaw_of, Grab, GrabAxes, Offset};
use glam::{Affine3A, Vec2, Vec3};

/// The chaperone calls the engine needs.
pub trait Runtime {
    /// Working zero poses (standing, seated): standing/seated → raw.
    fn working_zero(&self) -> (Option<Affine3A>, Option<Affine3A>);
    fn set_working_zero(&self, standing: &Affine3A, seated: &Affine3A);
    fn show_preview(&self, on: bool);
    /// Working copy back to live.
    fn revert(&self);
    fn commit_live(&self) -> bool;
    /// Live collision bounds: each quad's 4 corners, standing space.
    fn live_bounds(&self) -> Vec<[[f32; 3]; 4]>;
    fn force_bounds(&self, on: bool);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub fn index(self) -> usize {
        self as usize
    }
    pub const BOTH: [Side; 2] = [Side::Left, Side::Right];
}

/// Controller families with known shapes (for Fix floor).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pad {
    /// HTC Vive wand.
    Wand,
    /// Valve Index.
    Knuckles,
    #[default]
    Other,
}

impl Pad {
    /// From `Prop_ControllerType_String`.
    pub fn from_type(t: &str) -> Pad {
        match t {
            "vive_controller" => Pad::Wand,
            "knuckles" => Pad::Knuckles,
            _ => Pad::Other,
        }
    }

    /// How high the tracking origin sits above the floor with the
    /// controller lying on it, face up or face down. Measured values.
    fn rest_height(self, face_up: bool) -> f32 {
        match (self, face_up) {
            (Pad::Wand, true) => 0.062,
            (Pad::Wand, false) => 0.006,
            (Pad::Knuckles, true) => 0.0285,
            (Pad::Knuckles, false) => 0.031,
            (Pad::Other, _) => 0.0,
        }
    }
}

/// One frame of input.
#[derive(Clone, Debug, Default)]
pub struct Frame {
    /// Seconds, monotonic.
    pub now: f64,
    /// Raw-space poses; `None` = not tracking right now.
    pub hmd: Option<Affine3A>,
    pub hands: [Option<Affine3A>; 2],
    pub pads: [Pad; 2],
    /// Grab button held, per hand.
    pub grab: [bool; 2],
    /// Snap turn presses: -1 right, +1 left.
    pub snap: i32,
    /// Smooth turn: -1..1 (positive = left).
    pub smooth: f32,
    pub reset_pressed: bool,
    pub autoturn_toggle: bool,
    /// SteamVR events since the last frame.
    pub zero_pose_reset: bool,
    pub room_setup_started: bool,
    pub room_setup_committed: bool,
    pub dashboard_open: bool,
    /// The headset recenters by itself (Steam Frame and friends).
    pub self_recentering: bool,
}

/// What the UI shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    /// Room setup read; the playspace can move.
    pub ready: bool,
    /// SteamVR room setup is running; everything is paused.
    pub room_setup: bool,
    pub grabbing: Option<Side>,
    /// Physical turns since start (cable twist).
    pub turns: f32,
    /// Last thing worth telling the user.
    pub note: String,
}

#[derive(Clone, Copy, Debug)]
struct Base {
    standing: Affine3A,
    seated: Affine3A,
}

#[derive(Clone, Debug)]
struct FloorFix {
    samples: u32,
    side: Side,
    y: f32,
    roll_sin: f32,
    roll_cos: f32,
}

const FLOOR_SAMPLES: u32 = 25;
/// A frame where the hand "moved" further than this is a tracking glitch.
const GLITCH_M: f32 = 100.0;

pub struct Engine {
    pub offset: Offset,
    base: Option<Base>,
    /// What SteamVR has now (`None` = preview hidden).
    applied: Option<Offset>,
    grab: Option<(Side, Affine3A)>,
    was_held: [bool; 2],
    walls: Vec<Wall>,
    pub twist: Twist,
    autoturn: AutoTurn,
    resync_at: Option<f64>,
    room_setup: bool,
    floor: Option<FloorFix>,
    bounds_forced: bool,
    last_now: Option<f64>,
    pub status: Status,
}

impl Engine {
    /// Start from a clean working copy: whatever a crashed run left in
    /// the preview is thrown away first.
    pub fn new(rt: &dyn Runtime, offset: Offset) -> Engine {
        rt.show_preview(false);
        rt.revert();
        let mut e = Engine {
            offset,
            base: None,
            applied: None,
            grab: None,
            was_held: [false; 2],
            walls: Vec::new(),
            twist: Twist::default(),
            autoturn: AutoTurn::default(),
            resync_at: None,
            room_setup: false,
            floor: None,
            bounds_forced: false,
            last_now: None,
            status: Status::default(),
        };
        e.read_base(rt);
        e
    }

    /// Re-read the room setup (live config) as the base.
    fn read_base(&mut self, rt: &dyn Runtime) -> bool {
        let (st, se) = rt.working_zero();
        match st.filter(valid_zero_pose) {
            Some(standing) => {
                let seated = se.filter(valid_zero_pose).unwrap_or(standing);
                if let Some(old) = self.base {
                    self.twist
                        .frame_turned(space::wrap(yaw_of(&standing) - yaw_of(&old.standing)));
                }
                self.base = Some(Base { standing, seated });
                self.walls = walls_from_quads(&rt.live_bounds());
                self.applied = None;
                self.status.ready = true;
                true
            }
            None => {
                if st.is_some() {
                    tracing::warn!("ignoring an invalid zero pose from SteamVR: {st:?}");
                }
                false
            }
        }
    }

    /// The (base) room frame → standing frame with the current offset.
    fn standing_from_raw(&self, raw: &Affine3A) -> Option<Affine3A> {
        let b = self.base?;
        Some((b.standing * self.offset.affine()).inverse() * *raw)
    }

    /// Raw → room frame (room setup, no offset).
    fn room_from_raw(&self, raw: &Affine3A) -> Option<Affine3A> {
        Some(self.base?.standing.inverse() * *raw)
    }

    fn pivot(&self, s: &Settings, f: &Frame) -> Vec3 {
        match s.turn.pivot {
            Pivot::Center => Vec3::ZERO,
            Pivot::Head => f
                .hmd
                .and_then(|h| self.standing_from_raw(&h))
                .map(|p| Vec3::from(p.translation))
                .unwrap_or(Vec3::ZERO),
        }
    }

    pub fn reset_offset(&mut self) {
        if !self.offset.is_zero() {
            tracing::info!("offset reset (was {:?})", self.offset);
        }
        self.offset = Offset::ZERO;
        self.grab = None;
    }

    /// Start measuring the floor (both controllers, the lower one lying
    /// on the floor).
    pub fn fix_floor(&mut self) {
        self.floor = Some(FloorFix {
            samples: 0,
            side: Side::Left,
            y: 0.0,
            roll_sin: 0.0,
            roll_cos: 0.0,
        });
        self.status.note = "Measuring the floor: keep the controller still".into();
    }

    pub fn measuring_floor(&self) -> bool {
        self.floor.is_some()
    }

    /// Save `standing` as the room setup's zero pose in SteamVR.
    fn commit_base(&mut self, rt: &dyn Runtime, standing: Affine3A) -> bool {
        let Some(b) = self.base else { return false };
        rt.show_preview(false);
        rt.revert();
        rt.set_working_zero(&standing, &b.seated);
        let ok = rt.commit_live();
        rt.revert();
        self.read_base(rt);
        ok
    }

    /// Put the room setup back to how it was before the first floor fix.
    pub fn undo_floor(&mut self, rt: &dyn Runtime, s: &mut Settings) {
        let Some(orig) = s
            .floor
            .original
            .map(|m| space::from_m34(&m))
            .filter(valid_zero_pose)
        else {
            return;
        };
        if self.commit_base(rt, orig) {
            s.floor.original = None;
            s.floor.last_fix = None;
            self.status.note = "Floor fix undone".into();
        }
    }

    pub fn tick(&mut self, rt: &dyn Runtime, s: &mut Settings, f: &Frame) {
        let dt = self
            .last_now
            .map(|t| (f.now - t).clamp(0.0, 0.1) as f32)
            .unwrap_or(0.0);
        self.last_now = Some(f.now);

        // ── Room setup: hands off until it's done.
        if f.room_setup_started && !self.room_setup {
            tracing::info!("room setup started: pausing");
            self.room_setup = true;
            rt.show_preview(false);
            rt.revert();
            self.applied = None;
            self.grab = None;
        }
        if f.room_setup_committed && self.room_setup {
            tracing::info!("room setup done: new room, offset cleared");
            self.room_setup = false;
            self.offset = Offset::ZERO;
            self.read_base(rt);
        }
        self.status.room_setup = self.room_setup;
        if self.room_setup {
            return;
        }
        if self.base.is_none() && !self.read_base(rt) {
            return;
        }

        // ── Recenter.
        if f.zero_pose_reset {
            let keep = match s.recenter.offsets {
                OnRecenter::Keep => true,
                OnRecenter::Reset => false,
                OnRecenter::Auto => f.self_recentering,
            };
            if keep {
                // Bursts while a headset relocalises: wait for quiet.
                self.resync_at = Some(f.now);
            } else {
                rt.show_preview(false);
                rt.revert();
                self.read_base(rt);
                self.reset_offset();
                self.status.note = "Recentred: offset cleared".into();
            }
        }

        if f.reset_pressed {
            self.reset_offset();
        }

        // ── Twist (physical turns), from the head in the room frame.
        let head_room = f.hmd.and_then(|h| self.room_from_raw(&h));
        self.twist.update(head_room.map(|h| yaw_of(&h)));
        self.status.turns = self.twist.turns();

        if f.autoturn_toggle {
            s.autoturn.enabled = !s.autoturn.enabled;
        }

        if !f.dashboard_open {
            self.drag(s, f);
            let pivot = self.pivot(s, f);
            if f.snap != 0 {
                self.offset = self
                    .offset
                    .turned(f.snap.signum() as f32 * s.turn.snap_deg.to_radians(), pivot);
            }
            if f.smooth != 0.0 {
                self.offset = self.offset.turned(
                    f.smooth.clamp(-1.0, 1.0) * s.turn.smooth_dps.to_radians() * dt,
                    pivot,
                );
            }
            if let Some(h) = head_room {
                let p = Vec2::new(h.translation.x, h.translation.z);
                let a = self.autoturn.update(
                    &s.autoturn,
                    &self.walls,
                    p,
                    yaw_of(&h),
                    self.twist.total,
                    dt,
                );
                if a != 0.0 {
                    self.offset = self.offset.turned(a, pivot);
                }
            }
        }

        self.measure_floor(rt, s, f);

        // Keep mode: once the recenters have stopped (and you've let go),
        // re-read the new centre; `apply` puts the offset back on it.
        if let Some(t) = self.resync_at {
            if self.grab.is_none() && f.now - t >= s.recenter.quiet_ms as f64 / 1000.0 {
                tracing::info!("recentred: offset kept, re-applied on the new centre");
                self.resync_at = None;
                rt.show_preview(false);
                rt.revert();
                self.read_base(rt);
            }
        }

        // ── Bounds while moving.
        let moving = self.grab.is_some();
        let want = s.grab.show_bounds && moving;
        if want != self.bounds_forced {
            rt.force_bounds(want);
            self.bounds_forced = want;
        }

        self.apply(rt);
        s.offsets.last = self.offset;
    }

    fn drag(&mut self, s: &Settings, f: &Frame) {
        let enabled = [s.grab.left, s.grab.right];
        // The hand that pressed last wins (hand over hand climbing).
        for side in Side::BOTH {
            let i = side.index();
            let held = f.grab[i] && enabled[i];
            if held && !self.was_held[i] {
                if let Some(p) = f.hands[i] {
                    self.grab = Some((side, p));
                }
            }
            self.was_held[i] = held;
        }
        if let Some((side, _)) = self.grab {
            if !self.was_held[side.index()] {
                // Released: hand over to the other hand if it's still held.
                let other = if side == Side::Left {
                    Side::Right
                } else {
                    Side::Left
                };
                self.grab = match (self.was_held[other.index()], f.hands[other.index()]) {
                    (true, Some(p)) => Some((other, p)),
                    _ => None,
                };
            }
        }
        self.status.grabbing = self.grab.map(|g| g.0);
        let Some((side, prev)) = self.grab else {
            return;
        };
        let Some(now) = f.hands[side.index()] else {
            return;
        }; // lost tracking: hold still
        let Some(b) = self.base else { return };
        let axes = GrabAxes {
            horizontal: true,
            vertical: !s.grab.lock_y,
            turn: s.grab.turn_with_hand,
            speed: s.grab.speed.clamp(0.1, 10.0),
        };
        let pivot = self.pivot(s, f);
        let mut next = Grab::new(&b.standing, self.offset, prev).follow(&now, axes, pivot);
        if s.grab.lock_x {
            next.pos[0] = self.offset.pos[0];
        }
        if s.grab.lock_z {
            next.pos[2] = self.offset.pos[2];
        }
        let jump = Vec3::from(next.pos) - Vec3::from(self.offset.pos);
        if jump.abs().max_element() > GLITCH_M {
            tracing::warn!("dropped a tracking glitch frame ({jump} m)");
        } else {
            if jump.length() > 1.0 {
                tracing::info!("large drag step {jump} m");
            }
            self.offset = next;
        }
        self.grab = Some((side, now));
    }

    fn measure_floor(&mut self, rt: &dyn Runtime, s: &mut Settings, f: &Frame) {
        let Some(mut m) = self.floor.take() else {
            return;
        };
        let room = |i: usize| f.hands[i].and_then(|p| self.room_from_raw(&p));
        let (Some(l), Some(r)) = (room(0), room(1)) else {
            self.status.note = "Fix floor needs both controllers tracking".into();
            return;
        };
        if m.samples == 0 {
            m.side = if l.translation.y <= r.translation.y {
                Side::Left
            } else {
                Side::Right
            };
            m.y = if m.side == Side::Left {
                l.translation.y
            } else {
                r.translation.y
            };
        }
        let p = if m.side == Side::Left { l } else { r };
        let roll = p.matrix3.x_axis.y.atan2(p.matrix3.y_axis.y);
        m.roll_sin += roll.sin();
        m.roll_cos += roll.cos();
        m.samples += 1;
        if m.samples < FLOOR_SAMPLES {
            self.floor = Some(m);
            return;
        }
        let roll = m.roll_sin.atan2(m.roll_cos);
        let face_up = roll.abs() <= std::f32::consts::FRAC_PI_2;
        let dy = space::floor_fix(m.y, f.pads[m.side.index()].rest_height(face_up));
        let Some(b) = self.base else { return };
        // Keep the room setup from before the *first* fix, for Undo.
        s.floor.original.get_or_insert(space::to_m34(&b.standing));
        if self.commit_base(
            rt,
            b.standing * Affine3A::from_translation(Vec3::new(0.0, dy, 0.0)),
        ) {
            s.floor.last_fix = Some(s.floor.last_fix.unwrap_or(0.0) + dy);
            self.status.note = format!("Floor moved {:+.1} cm", -dy * 100.0);
            tracing::info!("floor fixed by {dy:+.4} m");
        } else {
            self.status.note = "SteamVR didn't accept the floor fix".into();
        }
    }

    /// Push the offset to SteamVR if it changed.
    fn apply(&mut self, rt: &dyn Runtime) {
        let Some(b) = self.base else { return };
        let want = (!self.offset.is_zero() || self.grab.is_some()).then_some(self.offset);
        if want == self.applied {
            return;
        }
        match want {
            Some(o) => {
                let (st, se) = space::zero_poses(&b.standing, &b.seated, &o);
                rt.set_working_zero(&st, &se);
                rt.show_preview(true);
            }
            None => {
                rt.show_preview(false);
                rt.revert();
            }
        }
        self.applied = want;
    }

    /// Clean exit: SteamVR gets its room setup back.
    pub fn shutdown(&mut self, rt: &dyn Runtime) {
        if self.bounds_forced {
            rt.force_bounds(false);
        }
        rt.show_preview(false);
        rt.revert();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Fake {
        live: RefCell<(Affine3A, Affine3A)>,
        working: RefCell<(Affine3A, Affine3A)>,
        preview: RefCell<bool>,
        commits: RefCell<u32>,
        garbage: RefCell<bool>,
    }

    impl Fake {
        fn new(base: Affine3A) -> Fake {
            let f = Fake::default();
            *f.live.borrow_mut() = (base, base);
            *f.working.borrow_mut() = (base, base);
            f
        }
        /// What a device at `raw` looks like to a game right now.
        fn standing(&self, raw: Affine3A) -> Affine3A {
            let z = if *self.preview.borrow() {
                self.working.borrow().0
            } else {
                self.live.borrow().0
            };
            z.inverse() * raw
        }
    }

    impl Runtime for Fake {
        fn working_zero(&self) -> (Option<Affine3A>, Option<Affine3A>) {
            if *self.garbage.borrow() {
                let g = space::from_m34(&[
                    [1.0, 0.0, 0.0, 1e5],
                    [0.0, 1.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0, 0.0],
                ]);
                return (Some(g), Some(g));
            }
            let w = *self.working.borrow();
            (Some(w.0), Some(w.1))
        }
        fn set_working_zero(&self, st: &Affine3A, se: &Affine3A) {
            *self.working.borrow_mut() = (*st, *se);
        }
        fn show_preview(&self, on: bool) {
            *self.preview.borrow_mut() = on;
        }
        fn revert(&self) {
            *self.working.borrow_mut() = *self.live.borrow();
        }
        fn commit_live(&self) -> bool {
            *self.live.borrow_mut() = *self.working.borrow();
            *self.commits.borrow_mut() += 1;
            true
        }
        fn live_bounds(&self) -> Vec<[[f32; 3]; 4]> {
            Vec::new()
        }
        fn force_bounds(&self, _: bool) {}
    }

    fn base() -> Affine3A {
        Affine3A::from_rotation_translation(Quat::from_rotation_y(0.4), Vec3::new(0.5, 0.0, -1.0))
    }

    fn at(x: f32, y: f32, z: f32) -> Affine3A {
        base() * Affine3A::from_translation(Vec3::new(x, y, z))
    }

    fn frame(now: f64) -> Frame {
        Frame {
            now,
            hmd: Some(at(0.0, 1.7, 0.0)),
            ..Default::default()
        }
    }

    fn grab_frame(now: f64, hand: Affine3A, held: bool) -> Frame {
        let mut f = frame(now);
        f.hands[1] = Some(hand);
        f.grab[1] = held;
        f
    }

    fn settings() -> Settings {
        let mut s = Settings::default();
        s.grab.turn_with_hand = false;
        s
    }

    #[test]
    fn a_fresh_start_reverts_what_a_crash_left_behind() {
        let rt = Fake::new(base());
        *rt.working.borrow_mut() = (
            Affine3A::from_translation(Vec3::X * 5.0),
            Affine3A::IDENTITY,
        );
        *rt.preview.borrow_mut() = true;
        let e = Engine::new(&rt, Offset::ZERO);
        assert!(!*rt.preview.borrow());
        assert!(rt.working.borrow().0.abs_diff_eq(base(), 1e-6));
        assert!(e.status.ready);
    }

    #[test]
    fn grabbing_drags_the_world_and_never_commits() {
        let rt = Fake::new(base());
        let mut s = settings();
        let mut e = Engine::new(&rt, Offset::ZERO);
        let h0 = at(0.2, 1.0, -0.4);
        e.tick(&rt, &mut s, &grab_frame(0.0, h0, true));
        let seen0 = rt.standing(h0).translation;
        // Pull the hand 50 cm back toward you.
        let h1 = at(0.2, 1.0, 0.1);
        for k in 1..=5 {
            e.tick(
                &rt,
                &mut s,
                &grab_frame(k as f64 * 0.011, at(0.2, 1.0, -0.4 + 0.1 * k as f32), true),
            );
        }
        // The grabbed point stays put in the game while the hand moved.
        assert!((rt.standing(h1).translation - seen0).length() < 1e-4);
        assert!(*rt.preview.borrow());
        assert_eq!(*rt.commits.borrow(), 0);
        // Let go: the offset stays.
        e.tick(&rt, &mut s, &grab_frame(0.1, h1, false));
        assert!(!e.offset.is_zero());
        assert!((e.offset.pos[2] - 0.5).abs() < 1e-3, "{:?}", e.offset);
    }

    #[test]
    fn a_disabled_hand_does_nothing() {
        let rt = Fake::new(base());
        let mut s = settings();
        s.grab.right = false;
        let mut e = Engine::new(&rt, Offset::ZERO);
        e.tick(&rt, &mut s, &grab_frame(0.0, at(0.0, 1.0, 0.0), true));
        e.tick(&rt, &mut s, &grab_frame(0.1, at(0.0, 1.0, 1.0), true));
        assert!(e.offset.is_zero());
    }

    #[test]
    fn a_glitch_frame_is_dropped() {
        let rt = Fake::new(base());
        let mut s = settings();
        let mut e = Engine::new(&rt, Offset::ZERO);
        e.tick(&rt, &mut s, &grab_frame(0.0, at(0.0, 1.0, 0.0), true));
        e.tick(&rt, &mut s, &grab_frame(0.01, at(0.0, 1.0, 500.0), true));
        assert!(e.offset.is_zero());
        // The next frame carries on from the glitched spot, no jump back.
        e.tick(&rt, &mut s, &grab_frame(0.02, at(0.0, 1.0, 500.1), true));
        assert!((e.offset.pos[2] - 0.1).abs() < 1e-3, "{:?}", e.offset);
    }

    #[test]
    fn zero_offset_hands_the_origin_back_to_steamvr() {
        let rt = Fake::new(base());
        let mut s = settings();
        let mut e = Engine::new(
            &rt,
            Offset {
                pos: [0.3, 0.0, 0.0],
                yaw: 0.0,
            },
        );
        e.tick(&rt, &mut s, &frame(0.0));
        assert!(*rt.preview.borrow());
        e.tick(
            &rt,
            &mut s,
            &Frame {
                reset_pressed: true,
                ..frame(0.1)
            },
        );
        assert!(!*rt.preview.borrow());
        assert!(rt.working.borrow().0.abs_diff_eq(base(), 1e-6));
    }

    #[test]
    fn recenter_clears_the_offset_on_ordinary_headsets() {
        let rt = Fake::new(base());
        let mut s = settings();
        let mut e = Engine::new(
            &rt,
            Offset {
                pos: [1.0, 0.0, 0.0],
                yaw: 0.5,
            },
        );
        e.tick(&rt, &mut s, &frame(0.0));
        // SteamVR recentres: live moves.
        let recentred = Affine3A::from_translation(Vec3::new(2.0, 0.0, 2.0));
        *rt.live.borrow_mut() = (recentred, recentred);
        e.tick(
            &rt,
            &mut s,
            &Frame {
                zero_pose_reset: true,
                ..frame(0.1)
            },
        );
        assert!(e.offset.is_zero());
        assert!(!*rt.preview.borrow());
    }

    #[test]
    fn self_recentering_headsets_keep_the_offset_after_a_quiet_spell() {
        let rt = Fake::new(base());
        let mut s = settings();
        let off = Offset {
            pos: [1.0, 0.0, 0.0],
            yaw: 0.5,
        };
        let mut e = Engine::new(&rt, off);
        e.tick(&rt, &mut s, &frame(0.0));
        let recentred = Affine3A::from_translation(Vec3::new(2.0, 0.0, 2.0));
        *rt.live.borrow_mut() = (recentred, recentred);
        // A burst of resets while relocalising.
        for k in 0..10 {
            e.tick(
                &rt,
                &mut s,
                &Frame {
                    zero_pose_reset: true,
                    self_recentering: true,
                    ..frame(0.1 + k as f64 * 0.1)
                },
            );
        }
        assert_eq!(e.offset, off);
        // 1.4 s after the last one: still waiting.
        e.tick(
            &rt,
            &mut s,
            &Frame {
                self_recentering: true,
                ..frame(2.4)
            },
        );
        let (z_wait, _) = rt.working_zero();
        assert!(!z_wait
            .unwrap()
            .abs_diff_eq(space::zero_poses(&recentred, &recentred, &off).0, 1e-4));
        // After 1.5 s of quiet: re-applied on the new centre.
        e.tick(
            &rt,
            &mut s,
            &Frame {
                self_recentering: true,
                ..frame(2.6)
            },
        );
        assert_eq!(e.offset, off);
        let (z, _) = rt.working_zero();
        assert!(z
            .unwrap()
            .abs_diff_eq(space::zero_poses(&recentred, &recentred, &off).0, 1e-4));
    }

    #[test]
    fn keep_mode_waits_for_the_grab_to_end() {
        let rt = Fake::new(base());
        let mut s = settings();
        s.recenter.offsets = OnRecenter::Keep;
        let mut e = Engine::new(&rt, Offset::ZERO);
        let h = at(0.0, 1.0, 0.0);
        e.tick(
            &rt,
            &mut s,
            &Frame {
                zero_pose_reset: true,
                ..grab_frame(0.0, h, true)
            },
        );
        e.tick(&rt, &mut s, &grab_frame(3.0, h, true));
        assert!(e.resync_at.is_some());
        e.tick(&rt, &mut s, &grab_frame(3.1, h, false));
        assert!(e.resync_at.is_none());
    }

    #[test]
    fn invalid_zero_poses_never_become_the_base() {
        let rt = Fake::new(base());
        let mut s = settings();
        let off = Offset {
            pos: [0.5, 0.0, 0.0],
            yaw: 0.0,
        };
        let mut e = Engine::new(&rt, off);
        e.tick(&rt, &mut s, &frame(0.0));
        *rt.garbage.borrow_mut() = true;
        e.tick(
            &rt,
            &mut s,
            &Frame {
                zero_pose_reset: true,
                self_recentering: true,
                ..frame(0.1)
            },
        );
        e.tick(
            &rt,
            &mut s,
            &Frame {
                self_recentering: true,
                ..frame(2.0)
            },
        );
        assert!(e.base.unwrap().standing.abs_diff_eq(base(), 1e-6));
    }

    #[test]
    fn recenters_dont_count_as_turns() {
        let rt = Fake::new(base());
        let mut s = settings();
        s.recenter.offsets = OnRecenter::Keep;
        let mut e = Engine::new(&rt, Offset::ZERO);
        let head = at(0.0, 1.7, 0.0);
        e.tick(
            &rt,
            &mut s,
            &Frame {
                hmd: Some(head),
                ..frame(0.0)
            },
        );
        // SteamVR recentres with a new heading; the head didn't move.
        let turned = base() * Affine3A::from_rotation_y(1.0);
        *rt.live.borrow_mut() = (turned, turned);
        e.tick(
            &rt,
            &mut s,
            &Frame {
                zero_pose_reset: true,
                hmd: Some(head),
                ..frame(0.1)
            },
        );
        e.tick(
            &rt,
            &mut s,
            &Frame {
                hmd: Some(head),
                ..frame(2.0)
            },
        );
        e.tick(
            &rt,
            &mut s,
            &Frame {
                hmd: Some(head),
                ..frame(2.1)
            },
        );
        assert!(e.twist.total.abs() < 1e-4, "{}", e.twist.total);
    }

    #[test]
    fn room_setup_pauses_and_starts_over() {
        let rt = Fake::new(base());
        let mut s = settings();
        let mut e = Engine::new(
            &rt,
            Offset {
                pos: [0.5, 0.0, 0.0],
                yaw: 0.0,
            },
        );
        e.tick(&rt, &mut s, &frame(0.0));
        e.tick(
            &rt,
            &mut s,
            &Frame {
                room_setup_started: true,
                ..frame(0.1)
            },
        );
        assert!(!*rt.preview.borrow() && e.status.room_setup);
        // Grabs do nothing meanwhile.
        e.tick(&rt, &mut s, &grab_frame(0.2, at(0.0, 1.0, 0.0), true));
        e.tick(&rt, &mut s, &grab_frame(0.3, at(0.0, 1.0, 1.0), true));
        let new_room = Affine3A::from_translation(Vec3::new(-1.0, 0.0, 0.0));
        *rt.live.borrow_mut() = (new_room, new_room);
        rt.revert();
        e.tick(
            &rt,
            &mut s,
            &Frame {
                room_setup_committed: true,
                ..frame(0.4)
            },
        );
        assert!(e.offset.is_zero());
        assert!(e.base.unwrap().standing.abs_diff_eq(new_room, 1e-6));
    }

    #[test]
    fn snap_turn_pivots_about_the_head() {
        let rt = Fake::new(base());
        let mut s = settings();
        let mut e = Engine::new(&rt, Offset::ZERO);
        let head = at(0.6, 1.7, 0.3);
        let before = rt.standing(head).translation;
        e.tick(
            &rt,
            &mut s,
            &Frame {
                snap: 1,
                hmd: Some(head),
                ..frame(0.0)
            },
        );
        let after = rt.standing(head);
        assert!(
            (after.translation.x - before.x).abs() < 1e-4
                && (after.translation.z - before.z).abs() < 1e-4
        );
        assert!((e.offset.yaw - 45f32.to_radians()).abs() < 1e-5);
    }

    #[test]
    fn the_dashboard_freezes_movement() {
        let rt = Fake::new(base());
        let mut s = settings();
        let mut e = Engine::new(&rt, Offset::ZERO);
        e.tick(
            &rt,
            &mut s,
            &Frame {
                dashboard_open: true,
                ..grab_frame(0.0, at(0.0, 1.0, 0.0), true)
            },
        );
        e.tick(
            &rt,
            &mut s,
            &Frame {
                dashboard_open: true,
                ..grab_frame(0.1, at(0.0, 1.0, 1.0), true)
            },
        );
        assert!(e.offset.is_zero());
    }

    #[test]
    fn fix_floor_moves_the_room_floor_to_the_controller() {
        let rt = Fake::new(base());
        let mut s = settings();
        let mut e = Engine::new(&rt, Offset::ZERO);
        e.fix_floor();
        // Index controller lying face up, its origin 8 cm up: the floor is
        // 8 - 2.85 = 5.15 cm higher than SteamVR thinks.
        let mut f = frame(0.0);
        f.hands = [Some(at(0.0, 0.08, 0.0)), Some(at(0.3, 1.0, 0.0))];
        f.pads = [Pad::Knuckles, Pad::Knuckles];
        for k in 0..FLOOR_SAMPLES {
            f.now = k as f64 * 0.011;
            e.tick(&rt, &mut s, &f);
        }
        assert!(!e.measuring_floor());
        assert_eq!(*rt.commits.borrow(), 1);
        let dy = s.floor.last_fix.unwrap();
        assert!((dy - 0.0515).abs() < 1e-4, "{dy}");
        // A controller lying there now reads 2.85 cm (its rest height).
        assert!((rt.standing(at(0.0, 0.08, 0.0)).translation.y - 0.0285).abs() < 1e-4);
        // A second fix, then Undo: back to the room setup from before both.
        e.fix_floor();
        for k in 0..FLOOR_SAMPLES {
            f.now = 1.0 + k as f64 * 0.011;
            e.tick(&rt, &mut s, &f);
        }
        e.undo_floor(&rt, &mut s);
        assert!(rt.live.borrow().0.abs_diff_eq(base(), 1e-6));
        assert!(s.floor.original.is_none() && s.floor.last_fix.is_none());
    }

    #[test]
    fn shutdown_gives_steamvr_its_room_back() {
        let rt = Fake::new(base());
        let mut s = settings();
        let mut e = Engine::new(
            &rt,
            Offset {
                pos: [2.0, 0.0, 0.0],
                yaw: 0.0,
            },
        );
        e.tick(&rt, &mut s, &frame(0.0));
        e.shutdown(&rt);
        assert!(!*rt.preview.borrow());
        assert!(rt.working.borrow().0.abs_diff_eq(base(), 1e-6));
        assert_eq!(*rt.commits.borrow(), 0);
    }
}
