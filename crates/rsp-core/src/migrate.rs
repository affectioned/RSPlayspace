//! Import settings from OpenVR Advanced Settings (OVRAS), so people
//! switching over keep their grab hands, turn steps, auto-turn and saved
//! offsets. Reads OVRAS's own settings file; never writes it.
//!
//! The file is a Qt ini at
//! `%APPDATA%\AdvancedSettings-Team\OVR Advanced Settings.ini`.

use crate::settings::{OnRecenter, Pivot, Profile, Settings, TurnStyle};
use crate::space::{wrap, Offset};
use std::collections::HashMap;
use std::path::PathBuf;

pub fn ovras_ini() -> Option<PathBuf> {
    // %APPDATA% on Windows; Qt's ini files live in ~/.config on Linux.
    let base = if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA")?)
    } else {
        crate::settings::config_home()
    };
    let p = base
        .join("AdvancedSettings-Team")
        .join("OVR Advanced Settings.ini");
    p.is_file().then_some(p)
}

/// OVRAS's ticks per second, for its per-tick smooth turn rate (it ran
/// once per frame; 90 Hz is the common case).
const OVRAS_TICK_HZ: f32 = 90.0;

/// A parsed Qt ini: section → key → raw value.
pub struct Ini(HashMap<String, HashMap<String, String>>);

impl Ini {
    pub fn parse(text: &str) -> Ini {
        let mut map: HashMap<String, HashMap<String, String>> = HashMap::new();
        let mut section = String::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with(';') {
                continue;
            }
            if let Some(s) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                // Qt percent-encodes "::" in group names.
                section = s.replace("%3A", ":");
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let v = v.trim();
                let v = v
                    .strip_prefix('"')
                    .and_then(|v| v.strip_suffix('"'))
                    .unwrap_or(v);
                map.entry(section.clone()).or_default().insert(
                    k.trim().to_string(),
                    v.replace("\\\"", "\"").replace("\\\\", "\\"),
                );
            }
        }
        Ini(map)
    }

    fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.0.get(section)?.get(key).map(String::as_str)
    }

    fn bool(&self, section: &str, key: &str) -> Option<bool> {
        match self.get(section, key)? {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    }

    fn num(&self, section: &str, key: &str) -> Option<f32> {
        self.get(section, key)?
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
    }
}

/// What an import changed, for the UI and the log.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub settings: usize,
    pub profiles: usize,
}

/// Apply OVRAS's settings onto `s`. Missing keys leave ours alone;
/// profiles with a name we already have are skipped.
pub fn import(ini: &Ini, s: &mut Settings) -> Report {
    let mut r = Report::default();
    const P: &str = "playspaceSettings";
    const R: &str = "rotationSettings";
    let mut set = |changed: bool| r.settings += changed as usize;

    if let Some(v) = ini.bool(P, "moveShortcutLeft") {
        s.grab.left = v;
        set(true);
    }
    if let Some(v) = ini.bool(P, "moveShortcutRight") {
        s.grab.right = v;
        set(true);
    }
    // OVRAS turns with the hand only if a turn hand is enabled.
    if let (Some(l), Some(rt)) = (ini.bool(P, "turnBindLeft"), ini.bool(P, "turnBindRight")) {
        s.grab.turn_with_hand = l || rt;
        set(true);
    }
    for (key, field) in [
        ("lockXToggle", &mut s.grab.lock_x),
        ("lockYToggle", &mut s.grab.lock_y),
        ("lockZToggle", &mut s.grab.lock_z),
    ] {
        if let Some(v) = ini.bool(P, key) {
            *field = v;
            set(true);
        }
    }
    if let Some(v) = ini.num(P, "dragMult") {
        s.grab.speed = v.clamp(0.25, 4.0);
        set(true);
    }
    if let (Some(d), Some(t)) = (ini.bool(P, "dragBounds"), ini.bool(P, "turnBounds")) {
        s.grab.show_bounds = d || t;
        set(true);
    }
    // Centidegrees.
    if let Some(v) = ini.num(P, "snapTurnAngle") {
        s.turn.snap_deg = (v / 100.0).clamp(5.0, 180.0);
        set(true);
    }
    // Centidegrees per tick → degrees per second.
    if let Some(v) = ini.num(P, "smoothTurnRate") {
        s.turn.smooth_dps = (v / 100.0 * OVRAS_TICK_HZ).clamp(10.0, 360.0);
        set(true);
    }
    if let Some(v) = ini.bool(P, "universeCenteredRotation") {
        s.turn.pivot = if v { Pivot::Center } else { Pivot::Head };
        set(true);
    }
    if let Some(v) = ini.get(P, "offsetsOnRecenter") {
        s.recenter.offsets = match v {
            "1" => OnRecenter::Reset,
            "2" => OnRecenter::Keep,
            _ => OnRecenter::Auto,
        };
        set(true);
    }

    let a = &mut s.autoturn;
    if let Some(v) = ini.bool(R, "autoturnEnabled") {
        a.enabled = v;
        set(true);
    }
    if let Some(v) = ini.num(R, "activationDistance") {
        a.distance = v.clamp(0.1, 1.0);
        set(true);
    }
    if let Some(v) = ini.num(R, "deactivateDistance") {
        a.rearm = v.clamp(0.0, 1.0);
        set(true);
    }
    if let Some(v) = ini.get(R, "autoturnMode") {
        a.style = if v == "0" {
            TurnStyle::Snap
        } else {
            TurnStyle::Smooth
        };
        set(true);
    }
    // Centidegrees per second.
    if let Some(v) = ini.num(R, "autoturnLinearTurnSpeed") {
        a.speed_dps = (v / 100.0).clamp(45.0, 900.0);
        set(true);
    }
    if let Some(v) = ini.bool(R, "autoturnUseCornerAngle") {
        a.corner_angle = v;
        set(true);
    }
    // Radians.
    if let Some(v) = ini.num(R, "cordDetanglingAngle") {
        a.untangle_deg = v.to_degrees().clamp(0.0, 90.0);
        set(true);
    }
    if let Some(v) = ini.num(R, "autoturnMinCordTangle") {
        a.untangle_turns = (v / std::f32::consts::TAU).clamp(0.5, 5.0);
        set(true);
    }

    // Offset profiles: numbered groups from 1, each with a name, the
    // x / y / z offset (metres, room-setup axes) and rotation
    // (centidegrees). Same axes as ours.
    for n in 1.. {
        let g = format!("MoveCenterTabController::OffsetProfile-{n}");
        if !ini.0.contains_key(&g) {
            break;
        }
        let name = ini
            .get(&g, "strings\\1\\strings")
            .unwrap_or("")
            .trim()
            .to_string();
        let d = |i: u32| {
            ini.num(&g, &format!("doubles\\{i}\\doubles"))
                .unwrap_or(0.0)
        };
        let rot = ini.num(&g, "ints\\1\\ints").unwrap_or(0.0);
        if name.is_empty() || s.offsets.profiles.iter().any(|p| p.name == name) {
            continue;
        }
        let offset = Offset {
            pos: [d(1), d(2), d(3)],
            yaw: wrap((rot / 100.0).to_radians()),
            ..Offset::ZERO
        };
        s.offsets.profiles.push(Profile { name, offset });
        r.profiles += 1;
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"[playspaceSettings]
lockXToggle=false
lockYToggle=true
lockZToggle=false
turnBindLeft=false
turnBindRight=true
turnBounds=false
moveShortcutLeft=true
moveShortcutRight=false
dragBounds=true
universeCenteredRotation=false
dragMult=2
snapTurnAngle=4500
smoothTurnRate=100
offsetsOnRecenter=2

[rotationSettings]
autoturnEnabled=true
autoturnUseCornerAngle=true
activationDistance=0.4
deactivateDistance=0.15
cordDetanglingAngle=0.2617993877991494
autoturnMinCordTangle=6.283185307179586
autoturnLinearTurnSpeed=45000
autoturnMode=0

[MoveCenterTabController%3A%3AOffsetProfile-1]
doubles\1\doubles=0.5
doubles\2\doubles=-0.25
doubles\3\doubles=1.5
doubles\size=3
ints\1\ints=9000
ints\size=1
strings\1\strings=Desk
strings\size=1

[MoveCenterTabController%3A%3AOffsetProfile-2]
doubles\1\doubles=0
doubles\2\doubles=0
doubles\3\doubles=0
ints\1\ints=-4500
strings\1\strings="Couch, left"
"#;

    #[test]
    fn imports_ovras_settings() {
        let mut s = Settings::default();
        let r = import(&Ini::parse(SAMPLE), &mut s);
        assert!(s.grab.left && !s.grab.right);
        assert!(s.grab.turn_with_hand && s.grab.lock_y && !s.grab.lock_x);
        assert!(s.grab.show_bounds);
        assert_eq!(s.grab.speed, 2.0);
        assert_eq!(s.turn.snap_deg, 45.0);
        assert_eq!(s.turn.smooth_dps, 90.0);
        assert_eq!(s.turn.pivot, Pivot::Head);
        assert_eq!(s.recenter.offsets, OnRecenter::Keep);
        assert!(s.autoturn.enabled);
        assert_eq!(s.autoturn.style, TurnStyle::Snap);
        assert_eq!(s.autoturn.speed_dps, 450.0);
        assert!((s.autoturn.untangle_deg - 15.0).abs() < 1e-3);
        assert!((s.autoturn.untangle_turns - 1.0).abs() < 1e-5);
        assert_eq!(r.profiles, 2);
        let desk = &s.offsets.profiles[0];
        assert_eq!(desk.name, "Desk");
        assert_eq!(desk.offset.pos, [0.5, -0.25, 1.5]);
        assert!((desk.offset.yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert_eq!(s.offsets.profiles[1].name, "Couch, left");
        assert!(r.settings >= 20, "{r:?}");
    }

    #[test]
    fn a_second_import_doesnt_duplicate_profiles() {
        let mut s = Settings::default();
        import(&Ini::parse(SAMPLE), &mut s);
        let r = import(&Ini::parse(SAMPLE), &mut s);
        assert_eq!(r.profiles, 0);
        assert_eq!(s.offsets.profiles.len(), 2);
    }

    #[test]
    fn missing_or_odd_values_keep_ours() {
        let mut s = Settings::default();
        let r = import(
            &Ini::parse("[playspaceSettings]\ndragMult=banana\nsnapTurnAngle=999999\n"),
            &mut s,
        );
        assert_eq!(s.grab.speed, 1.0);
        assert_eq!(s.turn.snap_deg, 180.0);
        assert_eq!(
            r,
            Report {
                settings: 1,
                profiles: 0
            }
        );
        assert_eq!(
            import(&Ini::parse(""), &mut Settings::default()),
            Report::default()
        );
    }
}

/// Imports this PC's real OVRAS settings into defaults and prints the
/// result (reads only; needs OVRAS installed).
#[cfg(test)]
#[test]
#[ignore]
fn imports_the_real_ovras_ini() {
    let p = ovras_ini().expect("no OVRAS settings on this PC");
    let mut s = Settings::default();
    let r = import(&Ini::parse(&std::fs::read_to_string(p).unwrap()), &mut s);
    println!("{r:?}\n{}", toml::to_string_pretty(&s).unwrap());
}
