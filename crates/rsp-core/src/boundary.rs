//! SteamVR's boundary: how visible it is, and (Steam Frame) whether the
//! headset switches to its cameras when you leave the playspace.
//!
//! Both are SteamVR settings. We only ever touch one while the user has
//! its option on. The first time we change a key, the value in effect is
//! remembered in settings.toml; turning the option off puts exactly that
//! back (removing our entry when it was SteamVR's default), so the user's
//! own tweaks survive. The settings store sits behind [`Store`] so all of
//! this is tested without SteamVR.

use serde::{Deserialize, Serialize};

/// One SteamVR setting. Booleans are stored as 0 / 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub section: &'static str,
    pub name: &'static str,
    pub is_bool: bool,
    /// What SteamVR uses when the user's file has no entry.
    pub default: i32,
}

/// Boundary opacity, 0 (invisible) to 255.
pub const ALPHA: Key = Key {
    section: "collisionBounds",
    name: "CollisionBoundsColorGammaA",
    is_bool: false,
    default: 153,
};

/// Steam Frame: show the cameras when you leave the playspace.
pub const ROOM_VIEW: Key = Key {
    section: "driver_cv",
    name: "enableCompositorRoomView",
    is_bool: true,
    default: 1,
};

/// SteamVR's whole boundary system (Settings > Developer > Chaperone
/// System). Off: no boundary lines, and a Steam Frame no longer forces its
/// cameras on when you leave the playspace (owner, 2026-12-01).
pub const DISABLE: Key = Key {
    section: "steamvr",
    name: "disableChaperone",
    is_bool: true,
    default: 0,
};

/// Alpha for the "Dim" choice.
pub const DIM_ALPHA: i32 = 50;

/// SteamVR's settings, as far as we need them.
pub trait Store {
    /// The value in effect (the user's, else the default); `None` if
    /// SteamVR can't say.
    fn get(&self, key: &Key) -> Option<i32>;
    /// Write the user's value. False if SteamVR refused.
    fn set(&self, key: &Key, value: i32) -> bool;
    /// Drop the user's value. False if SteamVR refused.
    fn remove(&self, key: &Key) -> bool;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Show {
    /// Leave SteamVR's boundary alone.
    #[default]
    Normal,
    Dim,
    Off,
}

impl Show {
    fn alpha(self) -> Option<i32> {
        match self {
            Show::Normal => None,
            Show::Dim => Some(DIM_ALPHA),
            Show::Off => Some(0),
        }
    }
}

/// What we know about a key we changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Remembered {
    /// The value in effect before our first change.
    pub original: Option<i32>,
    /// The value we last wrote.
    pub ours: Option<i32>,
}

/// Custom play area size limits and step, in metres.
pub const AREA_MIN_M: f32 = 2.0;
pub const AREA_MAX_M: f32 = 50.0;
pub const AREA_STEP_M: f32 = 0.5;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BoundaryCfg {
    pub show: Show,
    /// Steam Frame: don't switch to the cameras when leaving the playspace.
    /// Hidden in the UI (its only key kept the cameras on); restored if set.
    pub no_cameras: bool,
    /// Turn SteamVR's boundary system off (steamvr/disableChaperone).
    pub turned_off: bool,
    /// Steam Frame (preview only): preview a bigger play area than the
    /// real one, so the headset's own boundary lines and automatic
    /// cameras are pushed out to that size. Never saved to the room setup.
    pub custom_area: bool,
    /// Its width (x) and depth (z) in metres.
    pub size_x_m: f32,
    pub size_z_m: f32,
    /// Tables last (TOML).
    pub alpha: Remembered,
    pub room_view: Remembered,
    pub disable: Remembered,
}

impl Default for BoundaryCfg {
    fn default() -> Self {
        BoundaryCfg {
            show: Show::default(),
            no_cameras: false,
            turned_off: false,
            custom_area: false,
            size_x_m: 10.0,
            size_z_m: 10.0,
            alpha: Remembered::default(),
            room_view: Remembered::default(),
            disable: Remembered::default(),
        }
    }
}

impl BoundaryCfg {
    /// The custom play area (width, depth) when it is on, clamped to the
    /// allowed range (a hand-edited file can't ask for nonsense).
    pub fn custom_size(&self) -> Option<(f32, f32)> {
        let fix = |v: f32| {
            if v.is_finite() {
                v.clamp(AREA_MIN_M, AREA_MAX_M)
            } else {
                10.0
            }
        };
        self.custom_area
            .then(|| (fix(self.size_x_m), fix(self.size_z_m)))
    }
}

/// Bring `key` to `want` (`Some` = the option is on with this value,
/// `None` = off, give the user's value back). Cheap to call repeatedly:
/// it writes only when something differs.
pub fn sync(store: &dyn Store, key: &Key, want: Option<i32>, mem: &mut Remembered) {
    let Some(now) = store.get(key) else { return };
    match want {
        Some(w) => {
            // The first change remembers what the user had. A value that
            // is neither ours nor the remembered one was changed in
            // SteamVR since: that is now what we give back. SteamVR
            // putting its default back (a reset; we can't tell it from
            // the user choosing the default) keeps the original.
            let original = match (mem.original, mem.ours) {
                (Some(o), Some(ours)) if now == ours || now == o || now == key.default => o,
                _ => now,
            };
            if now != w && !store.set(key, w) {
                return;
            }
            mem.original = Some(original);
            mem.ours = Some(w);
        }
        None => {
            let (Some(orig), Some(ours)) = (mem.original, mem.ours) else {
                *mem = Remembered::default();
                return;
            };
            // Changed in SteamVR since we wrote it: it's theirs now.
            if now == ours && now != orig {
                restore(store, key, orig);
            }
            *mem = Remembered::default();
        }
    }
}

/// Put `orig` back: no entry at all when it is SteamVR's default.
fn restore(store: &dyn Store, key: &Key, orig: i32) {
    if orig == key.default && store.remove(key) && store.get(key) == Some(orig) {
        return;
    }
    store.set(key, orig);
}

/// Apply the user's boundary options. `steam_frame`: the headset is a
/// Steam Frame (the cameras option means nothing elsewhere).
pub fn apply(store: &dyn Store, cfg: &mut BoundaryCfg, steam_frame: bool) {
    sync(
        store,
        &DISABLE,
        cfg.turned_off.then_some(1),
        &mut cfg.disable,
    );
    // The Steam Frame draws its own boundary; SteamVR's opacity does
    // nothing there (tested), so give the user's value back.
    let alpha = if steam_frame { None } else { cfg.show.alpha() };
    sync(store, &ALPHA, alpha, &mut cfg.alpha);
    // Wanted but not a Frame (or not known yet): leave the key alone.
    if cfg.no_cameras && !steam_frame {
        return;
    }
    let want = cfg.no_cameras.then_some(0);
    sync(store, &ROOM_VIEW, want, &mut cfg.room_view);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[test]
    fn the_custom_area_is_off_by_default_and_old_files_load() {
        let old: BoundaryCfg = toml::from_str(
            "turned_off = true
",
        )
        .unwrap();
        assert!(old.turned_off && !old.custom_area);
        assert_eq!(old.custom_size(), None);
        let c = BoundaryCfg {
            custom_area: true,
            size_x_m: 500.0,
            size_z_m: f32::NAN,
            ..Default::default()
        };
        assert_eq!(c.custom_size(), Some((AREA_MAX_M, 10.0)));
    }

    /// A fake SteamVR: defaults plus the user's entries.
    #[derive(Default)]
    struct Fake {
        user: RefCell<HashMap<&'static str, i32>>,
        sets: RefCell<u32>,
        removes: RefCell<u32>,
        refuse: RefCell<bool>,
    }

    impl Fake {
        fn with(entries: &[(&Key, i32)]) -> Fake {
            let f = Fake::default();
            for (k, v) in entries {
                f.user.borrow_mut().insert(k.name, *v);
            }
            f
        }
        fn entry(&self, k: &Key) -> Option<i32> {
            self.user.borrow().get(k.name).copied()
        }
        fn put(&self, k: &Key, v: i32) {
            self.user.borrow_mut().insert(k.name, v);
        }
        fn writes(&self) -> u32 {
            *self.sets.borrow() + *self.removes.borrow()
        }
    }

    impl Store for Fake {
        fn get(&self, k: &Key) -> Option<i32> {
            Some(self.entry(k).unwrap_or(k.default))
        }
        fn set(&self, k: &Key, v: i32) -> bool {
            if *self.refuse.borrow() {
                return false;
            }
            *self.sets.borrow_mut() += 1;
            self.put(k, v);
            true
        }
        fn remove(&self, k: &Key) -> bool {
            *self.removes.borrow_mut() += 1;
            self.user.borrow_mut().remove(k.name);
            true
        }
    }

    fn cfg(show: Show, no_cameras: bool) -> BoundaryCfg {
        BoundaryCfg {
            show,
            no_cameras,
            ..Default::default()
        }
    }

    #[test]
    fn a_steam_frame_gets_its_opacity_back() {
        // Hidden was chosen before we knew the Frame ignores it.
        let f = Fake::default();
        let mut c = cfg(Show::Off, false);
        apply(&f, &mut c, false);
        assert_eq!(f.entry(&ALPHA), Some(0));
        apply(&f, &mut c, true);
        assert_eq!(f.entry(&ALPHA), None, "opacity back to SteamVR's default");
        assert_eq!(
            c.show,
            Show::Off,
            "the choice itself is kept for other headsets"
        );
    }

    #[test]
    fn turning_the_boundary_off_and_back_on() {
        let f = Fake::default();
        let mut c = BoundaryCfg {
            turned_off: true,
            ..Default::default()
        };
        apply(&f, &mut c, true);
        assert_eq!(f.entry(&DISABLE), Some(1), "steamvr/disableChaperone set");
        assert_eq!(c.disable.original, Some(0));
        apply(&f, &mut c, true);
        assert_eq!(f.writes(), 1, "nothing rewritten while it stays off");
        c.turned_off = false;
        apply(&f, &mut c, true);
        assert_eq!(
            f.entry(&DISABLE),
            None,
            "back to SteamVR's default, no entry"
        );
        assert_eq!(c.disable, Remembered::default());
    }

    #[test]
    fn a_boundary_the_user_had_already_turned_off_stays_off() {
        // Turned off in SteamVR's Developer settings before RSPlayspace.
        let f = Fake::with(&[(&DISABLE, 1)]);
        let mut c = BoundaryCfg {
            turned_off: true,
            ..Default::default()
        };
        apply(&f, &mut c, true);
        c.turned_off = false;
        apply(&f, &mut c, true);
        assert_eq!(f.entry(&DISABLE), Some(1), "their own choice is kept");
    }

    #[test]
    fn nothing_is_touched_while_everything_is_off() {
        let f = Fake::with(&[(&ALPHA, 99)]);
        let mut c = BoundaryCfg::default();
        apply(&f, &mut c, true);
        apply(&f, &mut c, true);
        assert_eq!(f.writes(), 0);
        assert_eq!(f.entry(&ALPHA), Some(99));
        assert_eq!(c, BoundaryCfg::default());
    }

    #[test]
    fn hiding_remembers_the_default_and_removes_our_entry_after() {
        let f = Fake::default();
        let mut c = cfg(Show::Off, false);
        apply(&f, &mut c, false);
        assert_eq!(f.entry(&ALPHA), Some(0));
        assert_eq!(
            c.alpha,
            Remembered {
                original: Some(153),
                ours: Some(0)
            }
        );
        c.show = Show::Normal;
        apply(&f, &mut c, false);
        assert_eq!(f.entry(&ALPHA), None, "default again, no entry left");
        assert_eq!(c.alpha, Remembered::default());
    }

    #[test]
    fn a_custom_original_comes_back_exactly() {
        let f = Fake::with(&[(&ALPHA, 200)]);
        let mut c = cfg(Show::Dim, false);
        apply(&f, &mut c, false);
        assert_eq!(f.entry(&ALPHA), Some(DIM_ALPHA));
        // Dim to Off keeps the very first original.
        c.show = Show::Off;
        apply(&f, &mut c, false);
        assert_eq!(f.entry(&ALPHA), Some(0));
        assert_eq!(c.alpha.original, Some(200));
        c.show = Show::Normal;
        apply(&f, &mut c, false);
        assert_eq!(f.entry(&ALPHA), Some(200));
        assert_eq!(c.alpha, Remembered::default());
    }

    #[test]
    fn an_original_equal_to_the_default_but_stored_is_put_back_as_default() {
        // The user's file has 153 spelled out; either way it reads 153.
        let f = Fake::with(&[(&ALPHA, 153)]);
        let mut c = cfg(Show::Off, false);
        apply(&f, &mut c, false);
        c.show = Show::Normal;
        apply(&f, &mut c, false);
        assert_eq!(f.get(&ALPHA), Some(153));
    }

    #[test]
    fn a_restart_applies_again_without_losing_the_original() {
        let f = Fake::with(&[(&ALPHA, 120)]);
        let mut c = cfg(Show::Off, false);
        apply(&f, &mut c, false);
        // Stored and reloaded (new run), SteamVR still has our value.
        let mut c: BoundaryCfg = toml::from_str(&toml::to_string_pretty(&c).unwrap()).unwrap();
        let before = f.writes();
        apply(&f, &mut c, false);
        assert_eq!(f.writes(), before, "already in place, nothing written");
        c.show = Show::Normal;
        apply(&f, &mut c, false);
        assert_eq!(f.entry(&ALPHA), Some(120));
    }

    #[test]
    fn steamvr_resetting_the_value_is_corrected_and_the_original_kept() {
        let f = Fake::with(&[(&ALPHA, 120)]);
        let mut c = cfg(Show::Off, false);
        apply(&f, &mut c, false);
        // SteamVR put its default back while we were away.
        f.user.borrow_mut().remove(ALPHA.name);
        apply(&f, &mut c, false);
        assert_eq!(f.entry(&ALPHA), Some(0));
        c.show = Show::Normal;
        apply(&f, &mut c, false);
        assert_eq!(f.entry(&ALPHA), Some(120), "the 120 survived the reset");
    }

    #[test]
    fn a_value_the_user_changed_in_steamvr_is_theirs() {
        let f = Fake::default();
        let mut c = cfg(Show::Off, false);
        apply(&f, &mut c, false);
        // Changed elsewhere to 77 while on: we take it back to our value
        // while the option is on, but 77 is what we give back later.
        f.put(&ALPHA, 77);
        apply(&f, &mut c, false);
        assert_eq!(f.entry(&ALPHA), Some(0));
        assert_eq!(c.alpha.original, Some(77));
        c.show = Show::Normal;
        apply(&f, &mut c, false);
        assert_eq!(f.entry(&ALPHA), Some(77));
        // Changed elsewhere while we are off the hook: leave it alone.
        let mut c = cfg(Show::Off, false);
        apply(&f, &mut c, false);
        f.put(&ALPHA, 31);
        c.show = Show::Normal;
        apply(&f, &mut c, false);
        assert_eq!(f.entry(&ALPHA), Some(31));
        assert_eq!(c.alpha, Remembered::default());
    }

    #[test]
    fn cameras_only_on_a_steam_frame() {
        let f = Fake::default();
        let mut c = cfg(Show::Normal, true);
        apply(&f, &mut c, false);
        assert_eq!(f.writes(), 0, "not a Frame: untouched");
        assert_eq!(c.room_view, Remembered::default());
        apply(&f, &mut c, true);
        assert_eq!(f.entry(&ROOM_VIEW), Some(0));
        assert_eq!(c.room_view.original, Some(1));
        // The headset isn't recognised for a moment: nothing is undone.
        apply(&f, &mut c, false);
        assert_eq!(f.entry(&ROOM_VIEW), Some(0));
        c.no_cameras = false;
        apply(&f, &mut c, true);
        assert_eq!(f.entry(&ROOM_VIEW), None, "SteamVR's default again");
        assert_eq!(c.room_view, Remembered::default());
    }

    #[test]
    fn a_refused_write_is_not_remembered() {
        let f = Fake::default();
        *f.refuse.borrow_mut() = true;
        let mut c = cfg(Show::Off, false);
        apply(&f, &mut c, false);
        assert_eq!(c.alpha, Remembered::default());
        *f.refuse.borrow_mut() = false;
        apply(&f, &mut c, false);
        assert_eq!(f.entry(&ALPHA), Some(0));
    }

    #[test]
    fn the_two_options_are_independent() {
        let f = Fake::default();
        let mut c = cfg(Show::Off, true);
        apply(&f, &mut c, true);
        c.show = Show::Normal;
        apply(&f, &mut c, true);
        assert_eq!(f.entry(&ALPHA), None);
        assert_eq!(f.entry(&ROOM_VIEW), Some(0));
    }
}
