//! RSPlayspace: move, turn and level your SteamVR playspace.
//!
//! - no flags: run with SteamVR (it's an overlay app; SteamVR starts it).
//! - `--screenshot <dir>`: render every dashboard tab to 1920 × 1080 PNGs
//!   (store pictures, UI checks), no headset.

// A GUI app: never opens a console window.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod gpu;
mod steady;
mod ui;
mod vr;

use anyhow::{Context, Result};
use rsp_core::settings::Settings;
use std::path::{Path, PathBuf};

/// The release tag's version (with any `-beta.N`), stamped by the release
/// workflow; a local build shows the Cargo version.
pub const VERSION: &str = match option_env!("RSP_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};

/// The commit a release was built from (empty for local builds).
pub const COMMIT: &str = match option_env!("RSP_COMMIT") {
    Some(c) => c,
    None => "",
};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    init_logging();
    let r = match args.first().map(String::as_str) {
        Some("--screenshot") => screenshots(Path::new(
            args.get(1).map(String::as_str).unwrap_or("screenshots"),
        )),
        Some("--version") => {
            println!("rsplayspace {VERSION} {COMMIT}");
            Ok(())
        }
        _ => run_vr(),
    };
    if let Err(e) = r {
        tracing::error!("{e:#}");
        std::process::exit(1);
    }
}

fn run_vr() -> Result<()> {
    let Some(_one) = single_instance() else {
        tracing::info!("already running");
        return Ok(());
    };
    let path = Settings::path();
    let first_run = !path.exists();
    let mut s = Settings::load(&path);
    tracing::info!(
        "RSPlayspace {} {} starting; settings {}",
        VERSION,
        COMMIT,
        path.display()
    );
    // Switching from OpenVR Advanced Settings: bring its settings over once.
    let mut note = None;
    if first_run {
        if let Some(r) = import_ovras(&mut s) {
            note = Some(format!(
                "Brought over your OpenVR Advanced Settings ({} saved offsets)",
                r.profiles
            ));
            if let Err(e) = s.save(&path) {
                tracing::warn!("saving imported settings: {e:#}");
            }
        }
    }
    vr::run(&path, s, note)
}

/// Import OpenVR Advanced Settings' settings into `s`, if it has any.
pub fn import_ovras(s: &mut Settings) -> Option<rsp_core::migrate::Report> {
    use rsp_core::migrate;
    let p = migrate::ovras_ini()?;
    let text = std::fs::read_to_string(&p)
        .map_err(|e| tracing::warn!("reading {}: {e}", p.display()))
        .ok()?;
    let r = migrate::import(&migrate::Ini::parse(&text), s);
    tracing::info!(
        "imported from OpenVR Advanced Settings: {} settings, {} saved offsets",
        r.settings,
        r.profiles
    );
    Some(r)
}

/// Log to `%APPDATA%\RSPlayspace\rsplayspace.log` (fresh each run) and
/// stderr. `RUST_LOG` overrides the level.
fn init_logging() {
    use tracing_subscriber::{fmt, prelude::*, EnvFilter};
    let dir = Settings::dir();
    let _ = std::fs::create_dir_all(&dir);
    let file = std::fs::File::create(dir.join("rsplayspace.log")).ok();
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new(
            // During the beta, rsp_core at debug: room-setup checks, grabs
            // and the dashboard, so a tester's log explains a bug report.
            // Local only (a few hundred KB an hour on a Steam Frame).
            "info,rsp_core=debug,wgpu_core=warn,wgpu_hal=warn,naga=warn",
        )
    });
    let reg = tracing_subscriber::registry()
        .with(filter)
        .with(fmt::layer().with_writer(std::io::stderr));
    match file {
        Some(f) => reg
            .with(
                fmt::layer()
                    .with_ansi(false)
                    .with_writer(std::sync::Mutex::new(f)),
            )
            .init(),
        None => reg.init(),
    }
}

/// Two copies would fight over the playspace: only the first one runs.
#[cfg(windows)]
fn single_instance() -> Option<windows::Win32::Foundation::HANDLE> {
    use windows::core::w;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    // SAFETY: a named mutex, held (never closed) for the process lifetime.
    unsafe {
        let h = CreateMutexW(None, true, w!("Local\\RSPlayspace.single-instance")).ok()?;
        let exists =
            GetLastError().err().map(|e| e.code()) == Some(ERROR_ALREADY_EXISTS.to_hresult());
        (!exists).then_some(h)
    }
}

#[cfg(not(windows))]
fn single_instance() -> Option<()> {
    Some(())
}

/// Every tab as a PNG (store pictures, and checking the UI without VR).
fn screenshots(dir: &Path) -> Result<()> {
    use rsp_core::engine::Status;
    use rsp_core::space::Offset;
    std::fs::create_dir_all(dir)?;
    let g = gpu::Gpu::new()?;
    let mut s = Settings::default();
    s.offsets.profiles.push(rsp_core::settings::Profile {
        name: "Desk".into(),
        offset: Offset {
            pos: [-0.4, 0.0, 1.1],
            yaw: 0.5,
        },
    });
    for (name, pos, yaw) in [
        ("Couch", [1.2, 0.0, -0.6], -1.57),
        ("Cockpit", [0.0, -0.35, 0.4], 0.0),
    ] {
        s.offsets.profiles.push(rsp_core::settings::Profile {
            name: name.into(),
            offset: Offset { pos, yaw },
        });
    }
    s.floor.last_fix = Some(0.023);
    let status = Status {
        ready: true,
        turns: 1.6,
        note: "Floor moved -2.3 cm".into(),
        ..Default::default()
    };
    let offset = Offset {
        pos: [-0.3, 0.05, 1.2],
        yaw: 0.26,
    };
    let tabs = [
        (ui::Tab::Move, "dashboard-move"),
        (ui::Tab::Turn, "dashboard-turn"),
        (ui::Tab::Floor, "dashboard-floor"),
        (ui::Tab::AutoTurn, "dashboard-autoturn"),
        (ui::Tab::Profiles, "dashboard-profiles"),
    ];
    let mut written: Vec<PathBuf> = Vec::new();
    for (tab, name) in tabs {
        // 1920 × 1080 (store size) with the dashboard's layout: the same
        // 1067 × 600 points as in VR, drawn at 1.8 px per point.
        let mut panel = gpu::Panel::new(&g, [1920, 1080], 1.8, false)?;
        let mut page = ui::Page::on(tab);
        let view = ui::View {
            status: &status,
            offset,
            measuring_floor: false,
            headset: "valve index",
            self_recentering: false,
            wireless: false,
            preview_only: false,
            version: VERSION,
            ovras_settings: true,
            ovras_autolaunch: Some(false),
        };
        // Twice: egui lays out on the first frame.
        for _ in 0..2 {
            panel.render(&g, egui::RawInput::default(), |ctx| {
                page.show(ctx, &mut s, &view);
            });
        }
        let rgba = panel.read_rgba(&g);
        let path = dir.join(format!("{name}.png"));
        let f =
            std::fs::File::create(&path).with_context(|| format!("creating {}", path.display()))?;
        let mut enc = png::Encoder::new(std::io::BufWriter::new(f), panel.size[0], panel.size[1]);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()?.write_image_data(&rgba)?;
        written.push(path);
    }
    for p in written {
        println!("{}", p.display());
    }
    Ok(())
}
