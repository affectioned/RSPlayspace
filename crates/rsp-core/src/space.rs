//! Playspace math. Pure, so every rule here is unit tested.
//!
//! SteamVR places the standing universe with its *zero pose* `Z`: the
//! transform from standing space to raw tracking space. A device at raw
//! pose `P` shows up in standing space at `Z⁻¹·P`. Room setup writes a
//! zero pose; call it the **base** `B`. We move the playspace by
//! composing an **offset** `O` onto it:
//!
//! ```text
//! Z = B · O        O = T(x, y, z) · Ry(yaw)
//! ```
//!
//! `O` is expressed in the base standing frame, so (x, y, z, yaw) mean
//! the same thing to the user whatever the room setup was. The floor
//! stays level, except while lying down: then `O` also has a tilt,
//! `O = T · Ry(yaw) · tilt`. SteamVR saves only a position and a yaw, so
//! a tilted offset can only ever be previewed, never saved.
//!
//! The seated universe moves with the standing one: `Zs = B·O·B⁻¹·Bs`.
//! The chaperone walls stay in the real room: their standing-space
//! corners become `O⁻¹·b`.

use glam::{Affine3A, Mat3A, Quat, Vec3, Vec3A};

/// Row-major 3x4, OpenVR's `HmdMatrix34_t` layout.
pub type M34 = [[f32; 4]; 3];

pub fn from_m34(m: &M34) -> Affine3A {
    Affine3A {
        matrix3: Mat3A::from_cols(
            Vec3A::new(m[0][0], m[1][0], m[2][0]),
            Vec3A::new(m[0][1], m[1][1], m[2][1]),
            Vec3A::new(m[0][2], m[1][2], m[2][2]),
        ),
        translation: Vec3A::new(m[0][3], m[1][3], m[2][3]),
    }
}

pub fn to_m34(a: &Affine3A) -> M34 {
    let (c, t) = (a.matrix3, a.translation);
    [
        [c.x_axis.x, c.y_axis.x, c.z_axis.x, t.x],
        [c.x_axis.y, c.y_axis.y, c.z_axis.y, t.y],
        [c.x_axis.z, c.y_axis.z, c.z_axis.z, t.z],
    ]
}

/// Heading of a pose about +Y, radians (0 = facing -Z, positive = turned
/// left / counter-clockwise seen from above).
pub fn yaw_of(a: &Affine3A) -> f32 {
    // Forward is -Z; project it on the floor.
    let f = -a.matrix3.z_axis;
    (-f.x).atan2(-f.z)
}

/// Wrap an angle to (-π, π].
pub fn wrap(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    let r = (a + std::f32::consts::PI).rem_euclid(t) - std::f32::consts::PI;
    if r <= -std::f32::consts::PI {
        r + t
    } else {
        r
    }
}

/// The playspace offset: a translation plus a turn about +Y, applied in
/// the base standing frame (see the module docs).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Offset {
    /// Metres. Positive y raises the floor up to you, which makes you
    /// "shorter" in apps; the UI flips the sign for "height".
    pub pos: [f32; 3],
    /// Radians, wrapped to (-π, π].
    pub yaw: f32,
    /// Lying down: a turn about a level axis, (x, z) of axis · radians.
    /// Never written to settings.
    #[serde(skip)]
    pub tilt: [f32; 2],
}

impl Offset {
    pub const ZERO: Offset = Offset {
        pos: [0.0; 3],
        yaw: 0.0,
        tilt: [0.0; 2],
    };

    pub fn affine(&self) -> Affine3A {
        let mut q = Quat::from_rotation_y(self.yaw);
        if self.is_tilted() {
            q *= Quat::from_scaled_axis(Vec3::new(self.tilt[0], 0.0, self.tilt[1]));
        }
        Affine3A::from_rotation_translation(q, Vec3::from(self.pos))
    }

    pub fn is_tilted(&self) -> bool {
        self.tilt != [0.0; 2]
    }

    /// The offset of any rigid transform, tilt included. (Yaw and tilt
    /// as twist and swing: unlike pitch and roll that has no trouble at
    /// 90°, where lying flat on your back is.)
    pub fn from_affine_tilted(a: &Affine3A) -> Offset {
        let q = Quat::from_mat3a(&a.matrix3).normalize();
        let n = q.y.hypot(q.w);
        let twist = if n > 1e-6 {
            Quat::from_xyzw(0.0, q.y / n, 0.0, q.w / n)
        } else {
            Quat::IDENTITY // upside down: any heading will do
        };
        let mut swing = twist.inverse() * q;
        if swing.w < 0.0 {
            swing = -swing;
        }
        let len = swing.x.hypot(swing.z);
        let k = if len > 1e-5 {
            2.0 * len.atan2(swing.w) / len
        } else {
            0.0
        };
        Offset {
            pos: Vec3::from(a.translation).into(),
            yaw: wrap(2.0 * twist.y.atan2(twist.w)),
            tilt: [swing.x * k, swing.z * k],
        }
    }

    /// Then apply `m` (in the *current* standing frame); a level offset
    /// stays exactly level.
    fn then(&self, m: Affine3A) -> Offset {
        let a = self.affine() * m;
        if self.is_tilted() {
            Offset::from_affine_tilted(&a)
        } else {
            Offset::from_affine(&a)
        }
    }

    /// Tilt the world about `head` (standing pose) until the head is
    /// upright, and lift it so the eyes are `eye_m` above the floor. The
    /// smallest turn that does it: flat on your back, the world's
    /// horizon is where your feet were.
    pub fn tilted_to(&self, head: &Affine3A, eye_m: f32) -> Offset {
        let p = Vec3::from(head.translation);
        let up = Vec3::from(head.matrix3.y_axis).normalize();
        let back = Affine3A::from_quat(Quat::from_rotation_arc(Vec3::Y, up));
        let lift = Vec3::new(0.0, p.y - eye_m, 0.0);
        Offset::from_affine_tilted(
            &(self.affine()
                * Affine3A::from_translation(p)
                * back
                * Affine3A::from_translation(lift - p)),
        )
    }

    /// Level again: the same heading and the same place in the world for
    /// `head` (standing pose), with the floor at `y`.
    pub fn levelled(&self, head: &Affine3A, y: f32) -> Offset {
        let room = self.affine().transform_point3(Vec3::from(head.translation));
        let at = Vec3::new(head.translation.x, 0.0, head.translation.z);
        let p = room - Quat::from_rotation_y(self.yaw) * at;
        Offset {
            pos: [p.x, y, p.z],
            yaw: self.yaw,
            tilt: [0.0; 2],
        }
    }

    /// The offset of a yaw-only rigid transform (any tilt is dropped).
    pub fn from_affine(a: &Affine3A) -> Offset {
        Offset {
            pos: Vec3::from(a.translation).into(),
            yaw: wrap(yaw_of(a)),
            tilt: [0.0; 2],
        }
    }

    pub fn is_zero(&self) -> bool {
        self.pos.iter().all(|v| v.abs() < 1e-5) && self.yaw.abs() < 1e-5 && !self.is_tilted()
    }

    /// Then move by `t` (metres, in the *current* standing frame).
    pub fn translated(&self, t: Vec3) -> Offset {
        self.then(Affine3A::from_translation(t))
    }

    /// Then turn by `angle` about the vertical line through `pivot`
    /// (a point in the *current* standing frame).
    pub fn turned(&self, angle: f32, pivot: Vec3) -> Offset {
        let p = Vec3::new(pivot.x, 0.0, pivot.z);
        let r = Affine3A::from_translation(p)
            * Affine3A::from_rotation_y(angle)
            * Affine3A::from_translation(-p);
        self.then(r)
    }
}

/// Live zero poses SteamVR should get for `base` moved by `off`:
/// (standing, seated).
pub fn zero_poses(base: &Affine3A, base_seated: &Affine3A, off: &Offset) -> (Affine3A, Affine3A) {
    let o = off.affine();
    let standing = *base * o;
    let seated = *base * o * base.inverse() * *base_seated;
    (standing, seated)
}

/// Standing-space chaperone wall corners that keep the walls where they
/// are in the room once `off` is applied.
pub fn moved_bounds(base_corners: &[[f32; 3]], off: &Offset) -> Vec<[f32; 3]> {
    let inv = off.affine().inverse();
    base_corners
        .iter()
        .map(|c| inv.transform_point3(Vec3::from(*c)).into())
        .collect()
}

/// A grab in progress: the offset and the hand's raw pose when it started.
#[derive(Clone, Copy, Debug)]
pub struct Grab {
    pub start: Offset,
    /// Zero pose (standing → raw) at the start of the grab.
    pub zero: Affine3A,
    /// The hand's raw pose at the start of the grab.
    pub hand: Affine3A,
}

/// Which parts of the hand's motion a grab follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrabAxes {
    pub horizontal: bool,
    pub vertical: bool,
    /// Turn with the hand's heading (space turn).
    pub turn: bool,
    /// Movement multiplier (1 = the world follows the hand exactly).
    pub speed: f32,
}

impl Grab {
    pub fn new(base: &Affine3A, start: Offset, hand_raw: Affine3A) -> Grab {
        Grab {
            start,
            zero: *base * start.affine(),
            hand: hand_raw,
        }
    }

    /// The offset that keeps the grabbed point (and, when turning, the
    /// hand's heading) fixed in standing space while the hand is at
    /// `hand_raw`. `turn_pivot`: the vertical axis to turn about, in the
    /// grab's standing frame (usually the HMD).
    pub fn follow(&self, hand_raw: &Affine3A, axes: GrabAxes, turn_pivot: Vec3) -> Offset {
        let inv = self.zero.inverse();
        let was = inv * self.hand;
        let now = inv * *hand_raw;
        let mut off = self.start;
        if axes.turn {
            // Keep the hand's heading: turn the world by how far it turned.
            let d = wrap(yaw_of(&now) - yaw_of(&was));
            off = off.turned(d, turn_pivot);
        }
        // Where the hand is now, seen from the (possibly turned) frame.
        let frame = (self.zero * self.start.affine().inverse() * off.affine()).inverse();
        let now_in = frame.transform_point3(Vec3::from(hand_raw.translation));
        let was_pt = Vec3::from(was.translation);
        let hand = now_in - was_pt;
        let mut t = hand * axes.speed;
        // Height follows the hand 1:1. The speed is for covering ground;
        // scaled, every dip of the hand while pulling yourself along
        // lifted or sank the floor by speed × the dip (tester at 2.8×:
        // the floor ended up far too high after walking).
        t.y = hand.y;
        if !axes.horizontal {
            t.x = 0.0;
            t.z = 0.0;
        }
        if !axes.vertical {
            t.y = 0.0;
        }
        off.translated(t)
    }
}

/// A zero pose SteamVR handed back is usable: finite, a rotation, and
/// not absurdly far away. Some headsets' getters fail and leave garbage
/// (a centre 100 km away), which must never become the base.
pub fn valid_zero_pose(a: &Affine3A) -> bool {
    let m = to_m34(a);
    let finite = m.iter().flatten().all(|v| v.is_finite());
    let rows_unit = m
        .iter()
        .all(|r| ((r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt() - 1.0).abs() <= 0.1);
    let near = m.iter().all(|r| r[3].abs() <= MAX_OFFSET_M);
    finite && rows_unit && near
}

/// SteamVR's working set stops accepting zero poses about 40 km out.
pub const MAX_OFFSET_M: f32 = 39_900.0;

/// Raw height correction that puts the floor where a controller resting
/// on it says it is. `controller_y`: the controller's standing-space
/// height lying on the floor; `rest_height`: how high its tracking
/// origin sits above the floor when lying there.
pub fn floor_fix(controller_y: f32, rest_height: f32) -> f32 {
    controller_y - rest_height
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-4
    }

    fn base() -> Affine3A {
        // A room setup that isn't identity: turned and shifted.
        Affine3A::from_rotation_translation(Quat::from_rotation_y(0.7), Vec3::new(1.5, 0.1, -2.0))
    }

    #[test]
    fn m34_round_trips() {
        let a = base();
        let b = from_m34(&to_m34(&a));
        assert!(a.abs_diff_eq(b, 1e-6));
        // Row-major: translation lives in the last column.
        let m = to_m34(&Affine3A::from_translation(Vec3::new(1.0, 2.0, 3.0)));
        assert_eq!([m[0][3], m[1][3], m[2][3]], [1.0, 2.0, 3.0]);
    }

    #[test]
    fn yaw_reads_heading() {
        assert!(yaw_of(&Affine3A::IDENTITY).abs() < 1e-6);
        let left = Affine3A::from_rotation_y(FRAC_PI_2);
        assert!((yaw_of(&left) - FRAC_PI_2).abs() < 1e-5);
        assert!((wrap(3.0 * std::f32::consts::PI) - std::f32::consts::PI).abs() < 1e-5);
        assert!((wrap(-0.5) + 0.5).abs() < 1e-6);
    }

    #[test]
    fn zero_offset_leaves_room_setup_alone() {
        let bs = Affine3A::from_translation(Vec3::new(0.0, 1.2, 0.3));
        let (z, zs) = zero_poses(&base(), &bs, &Offset::ZERO);
        assert!(z.abs_diff_eq(base(), 1e-6));
        assert!(zs.abs_diff_eq(bs, 1e-5));
    }

    #[test]
    fn seated_universe_moves_with_standing() {
        let b = base();
        let bs = Affine3A::from_rotation_translation(
            Quat::from_rotation_y(-0.3),
            Vec3::new(0.2, 1.1, 0.4),
        );
        let off = Offset {
            pos: [0.5, -0.2, 1.0],
            yaw: 0.9,
            ..Offset::ZERO
        };
        let (z, zs) = zero_poses(&b, &bs, &off);
        // Seated origin relative to standing origin is unchanged.
        let before = b.inverse() * bs;
        let after = z.inverse() * zs;
        assert!(before.abs_diff_eq(after, 1e-5));
    }

    #[test]
    fn bounds_stay_in_the_room() {
        let b = base();
        let off = Offset {
            pos: [0.4, 0.0, -1.0],
            yaw: 1.2,
            ..Offset::ZERO
        };
        let corner = [1.0, 2.5, -1.0];
        let moved = moved_bounds(&[corner], &off)[0];
        // Same raw (real room) point before and after.
        let raw_before = b.transform_point3(Vec3::from(corner));
        let (z, _) = zero_poses(&b, &Affine3A::IDENTITY, &off);
        let raw_after = z.transform_point3(Vec3::from(moved));
        assert!(close(raw_before, raw_after));
    }

    #[test]
    fn drag_keeps_the_grabbed_point_still() {
        let b = base();
        let start = Offset {
            pos: [0.2, 0.0, 0.1],
            yaw: 0.3,
            ..Offset::ZERO
        };
        let hand0 = Affine3A::from_translation(Vec3::new(0.3, 1.0, -0.5));
        let g = Grab::new(&b, start, hand0);
        let standing_before = (b * start.affine())
            .inverse()
            .transform_point3(Vec3::from(hand0.translation));
        // Pull the hand 40 cm toward you and 20 cm up (raw).
        let hand1 = Affine3A::from_translation(Vec3::new(0.3, 1.2, -0.1));
        let all = GrabAxes {
            horizontal: true,
            vertical: true,
            turn: false,
            speed: 1.0,
        };
        let off = g.follow(&hand1, all, Vec3::ZERO);
        let standing_after = (b * off.affine())
            .inverse()
            .transform_point3(Vec3::from(hand1.translation));
        assert!(
            close(standing_before, standing_after),
            "{standing_before} vs {standing_after}"
        );
        assert!((off.yaw - start.yaw).abs() < 1e-6);
    }

    #[test]
    fn speed_scales_ground_not_height() {
        let g = Grab::new(&Affine3A::IDENTITY, Offset::ZERO, Affine3A::IDENTITY);
        let hand = Affine3A::from_translation(Vec3::new(0.1, 0.1, 0.0));
        let axes = GrabAxes {
            horizontal: true,
            vertical: true,
            turn: false,
            speed: 3.0,
        };
        let a = g.follow(&hand, axes, Vec3::ZERO);
        let b = g.follow(&hand, GrabAxes { speed: 1.0, ..axes }, Vec3::ZERO);
        assert!((a.pos[0] - 3.0 * b.pos[0]).abs() < 1e-5, "ground at 3x");
        assert!((a.pos[1] - b.pos[1]).abs() < 1e-5, "height 1:1");
        assert!(b.pos[1].abs() > 0.05);
    }

    #[test]
    fn height_lock_ignores_vertical_motion() {
        let b = base();
        let g = Grab::new(
            &b,
            Offset::ZERO,
            Affine3A::from_translation(Vec3::new(0.0, 1.0, 0.0)),
        );
        let flat = GrabAxes {
            horizontal: true,
            vertical: false,
            turn: false,
            speed: 1.0,
        };
        let off = g.follow(
            &Affine3A::from_translation(Vec3::new(0.0, 0.5, 0.0)),
            flat,
            Vec3::ZERO,
        );
        assert!(off.is_zero(), "{off:?}");
    }

    #[test]
    fn turning_keeps_the_hand_heading_and_pivot() {
        let b = base();
        let hand0 = b * Affine3A::from_translation(Vec3::new(0.3, 1.0, -0.4));
        let g = Grab::new(&b, Offset::ZERO, hand0);
        // Turn the wrist 60° about its own vertical axis, in standing space.
        let hand1_std = Affine3A::from_rotation_translation(
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_3),
            Vec3::new(0.3, 1.0, -0.4),
        );
        let hand1 = b * hand1_std;
        let pivot = Vec3::new(0.0, 1.7, 0.0);
        let turn = GrabAxes {
            horizontal: false,
            vertical: false,
            turn: true,
            speed: 1.0,
        };
        let off = g.follow(&hand1, turn, pivot);
        assert!(
            (off.yaw.abs() - std::f32::consts::FRAC_PI_3).abs() < 1e-3,
            "{off:?}"
        );
        // The hand's heading in the new standing frame is back to 0.
        let seen = (b * off.affine()).inverse() * hand1;
        assert!(yaw_of(&seen).abs() < 1e-3);
        // The pivot (HMD) didn't move: same standing point maps to the
        // same raw point as before.
        let raw_before = b.transform_point3(pivot);
        let raw_after = (b * off.affine()).transform_point3(pivot);
        assert!(close(
            Vec3::new(raw_before.x, 0.0, raw_before.z),
            Vec3::new(raw_after.x, 0.0, raw_after.z)
        ));
    }

    #[test]
    fn offset_composition_stays_level() {
        let o = Offset {
            pos: [1.0, 0.0, 2.0],
            yaw: 0.5,
            ..Offset::ZERO
        }
        .turned(0.4, Vec3::new(1.0, 0.0, 0.0))
        .translated(Vec3::new(0.0, 0.3, 0.0));
        let a = o.affine();
        assert!((a.matrix3.y_axis - Vec3A::Y).length() < 1e-5);
        assert!((o.yaw - 0.9).abs() < 1e-5);
    }

    #[test]
    fn tilted_offsets_round_trip_even_flat_on_your_back() {
        for (axis, deg) in [
            (Vec3::X, 90.0f32),
            (Vec3::X, 120.0),
            (Vec3::Z, -90.0),
            (Vec3::new(0.6, 0.0, 0.8), 45.0),
        ] {
            let a = Affine3A::from_rotation_translation(
                Quat::from_rotation_y(2.0) * Quat::from_axis_angle(axis, deg.to_radians()),
                Vec3::new(1.0, 0.5, -2.0),
            );
            let o = Offset::from_affine_tilted(&a);
            assert!(o.affine().abs_diff_eq(a, 1e-5), "{axis} {deg}");
            assert!((o.yaw - 2.0).abs() < 1e-4);
        }
    }

    #[test]
    fn garbage_zero_poses_are_rejected() {
        assert!(valid_zero_pose(&base()));
        let mut far = base();
        far.translation.x = 100_000.0;
        assert!(!valid_zero_pose(&far));
        let mut nan = base();
        nan.matrix3.x_axis.y = f32::NAN;
        assert!(!valid_zero_pose(&nan));
        let squashed = Affine3A::from_scale(Vec3::splat(0.5));
        assert!(!valid_zero_pose(&squashed));
        let zeros = from_m34(&[[0.0; 4]; 3]);
        assert!(!valid_zero_pose(&zeros));
    }

    #[test]
    fn floor_fix_measures_from_the_controller() {
        assert!((floor_fix(0.12, 0.05) - 0.07).abs() < 1e-6);
        assert!((floor_fix(-0.03, 0.05) + 0.08).abs() < 1e-6);
    }
}
