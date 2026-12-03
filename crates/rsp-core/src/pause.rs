//! Telling other overlays about the paused offset.
//!
//! On a headset that refuses room saves, the offset is only a preview,
//! and it is dropped while SteamVR's dashboard is open. That moves the
//! whole standing universe by the offset at once, so every overlay an
//! app placed with an absolute transform jumps. While the offset is
//! withheld we publish the correction `D` (standing frame with the
//! offset → live standing frame), so apps can keep their overlays still:
//!
//! ```text
//! p_live = D · p_virtual        p_virtual = D⁻¹ · p_live
//! D = Zlive⁻¹ · Zoffset         (Zoffset = base · O, Zlive = base)
//! ```
//!
//! `D` is a rigid transform, yaw about +Y plus a translation, published
//! as x, y, z, yaw through IVRSettings (see [`Feed`] for the keys).

use crate::space::{self, Offset};
use glam::Affine3A;

/// IVRSettings section shared by our apps.
pub const SECTION: &str = "rsvr_apps";
pub const KEY_ACTIVE: &str = "roomPauseActive";
pub const KEY_X: &str = "roomPauseX";
pub const KEY_Y: &str = "roomPauseY";
pub const KEY_Z: &str = "roomPauseZ";
pub const KEY_YAW: &str = "roomPauseYaw";
/// Seconds since we started; only has to *change* at least once a second
/// while the pause is active (readers compare against their own clock).
pub const KEY_BEAT: &str = "roomPauseBeat";

/// How often the heartbeat is written while active.
const BEAT_EVERY_S: f64 = 0.5;

/// The correction `D`, in the live standing frame.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Correction {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// Radians about +Y.
    pub yaw: f32,
}

impl Correction {
    /// `D` for a base room and the offset being withheld.
    pub fn of(base: &Affine3A, base_seated: &Affine3A, off: &Offset) -> Correction {
        let with_offset = space::zero_poses(base, base_seated, off).0;
        let d = base.inverse() * with_offset;
        Correction {
            x: d.translation.x,
            y: d.translation.y,
            z: d.translation.z,
            yaw: space::wrap(space::yaw_of(&d)),
        }
    }

    /// `D` as a transform (what a reader builds from the four keys).
    pub fn affine(&self) -> Affine3A {
        Offset {
            pos: [self.x, self.y, self.z],
            yaw: self.yaw,
            ..Offset::ZERO
        }
        .affine()
    }

    fn close(&self, o: &Correction) -> bool {
        let c = |a: f32, b: f32| (a - b).abs() < 1e-4;
        c(self.x, o.x) && c(self.y, o.y) && c(self.z, o.z) && c(self.yaw, o.yaw)
    }
}

/// One settings write.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Write {
    /// The four floats, then `roomPauseActive = true` (in that order).
    Correction(Correction),
    /// `roomPauseActive = false`.
    Inactive,
    /// `roomPauseBeat = seconds`.
    Beat(f32),
}

/// Decides what to write, so settings are touched only when something
/// changed (and the heartbeat twice a second while active).
#[derive(Debug, Default)]
pub struct Feed {
    sent: Option<Correction>,
    beat_at: f64,
}

impl Feed {
    /// What to write now that the engine wants `want` published.
    pub fn step(&mut self, want: Option<Correction>, now: f64) -> Vec<Write> {
        let mut out = Vec::new();
        match (want, self.sent) {
            (Some(w), Some(s)) if w.close(&s) => {}
            (Some(w), _) => {
                out.push(Write::Correction(w));
                out.push(Write::Beat(now as f32));
                self.sent = Some(w);
                self.beat_at = now;
            }
            (None, Some(_)) => {
                out.push(Write::Inactive);
                self.sent = None;
            }
            (None, None) => {}
        }
        if out.is_empty() && self.sent.is_some() && now - self.beat_at >= BEAT_EVERY_S {
            out.push(Write::Beat(now as f32));
            self.beat_at = now;
        }
        out
    }

    /// Forget what was sent (the section was removed).
    pub fn reset(&mut self) {
        *self = Feed::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Quat, Vec3};

    fn base() -> Affine3A {
        Affine3A::from_rotation_translation(Quat::from_rotation_y(0.4), Vec3::new(0.5, 0.0, -1.0))
    }

    /// Shared with RSOverlay's tests: the offset below must give exactly
    /// this correction (and its inverse maps the point as listed).
    #[test]
    fn shared_test_vector() {
        let off = Offset {
            pos: [-1.0, -0.3, -0.6],
            yaw: 0.5,
            ..Offset::ZERO
        };
        let d = Correction::of(&base(), &base(), &off);
        assert!((d.x + 1.0).abs() < 1e-5 && (d.y + 0.3).abs() < 1e-5 && (d.z + 0.6).abs() < 1e-5);
        assert!((d.yaw - 0.5).abs() < 1e-5);
        // D · (1, 2, 3) with yaw 0.5: x = cos*1 + sin*3, z = -sin*1 + cos*3.
        let p = d.affine().transform_point3(Vec3::new(1.0, 2.0, 3.0));
        let (s, c) = 0.5f32.sin_cos();
        let want = Vec3::new(c + 3.0 * s - 1.0, 2.0 - 0.3, -s + 3.0 * c - 0.6);
        assert!((p - want).length() < 1e-5, "{p:?} vs {want:?}");
    }

    #[test]
    fn the_correction_moves_virtual_poses_to_live_ones() {
        let off = Offset {
            pos: [0.7, 0.1, -0.4],
            yaw: -1.1,
            ..Offset::ZERO
        };
        let (zl, zv) = (base(), space::zero_poses(&base(), &base(), &off).0);
        let raw = Affine3A::from_translation(Vec3::new(2.0, 1.0, -3.0));
        let live = zl.inverse() * raw;
        let virt = zv.inverse() * raw;
        let d = Correction::of(&base(), &base(), &off).affine();
        assert!((d * virt).abs_diff_eq(live, 1e-5));
    }

    fn d(x: f32) -> Correction {
        Correction {
            x,
            ..Default::default()
        }
    }

    #[test]
    fn publishes_on_change_beats_while_active_and_clears() {
        let mut f = Feed::default();
        assert!(f.step(None, 0.0).is_empty());
        let w = f.step(Some(d(1.0)), 1.0);
        assert_eq!(w[0], Write::Correction(d(1.0)));
        // Unchanged: quiet until the heartbeat is due.
        assert!(f.step(Some(d(1.0)), 1.2).is_empty());
        assert_eq!(f.step(Some(d(1.0)), 1.6), vec![Write::Beat(1.6)]);
        // Changed: rewritten.
        assert_eq!(f.step(Some(d(2.0)), 1.7)[0], Write::Correction(d(2.0)));
        assert_eq!(f.step(None, 1.8), vec![Write::Inactive]);
        assert!(f.step(None, 5.0).is_empty());
    }
}
