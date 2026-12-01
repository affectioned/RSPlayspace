//! Experiment (Steam Frame): does a huge *previewed* play area stop the
//! headset from forcing its cameras on when you leave the real playspace?
//!
//!     bounds_probe [minutes]          # default 10
//!
//! Shows a 40 × 40 m play area as SteamVR's working-set preview (never
//! saved), keeps it up, and puts everything back when it ends or is
//! stopped (Ctrl-C / SIGTERM: the preview is dropped with the process).

use rsp_openvr::sys::{HmdQuad_t, HmdVector3_t};
use rsp_openvr::OpenVr;
use std::time::{Duration, Instant};

const HALF: f32 = 20.0;
const WALL: f32 = 2.4;

fn wall(a: [f32; 2], b: [f32; 2]) -> HmdQuad_t {
    let p = |x: f32, y: f32, z: f32| HmdVector3_t { v: [x, y, z] };
    HmdQuad_t {
        vCorners: [
            p(a[0], 0.0, a[1]),
            p(b[0], 0.0, b[1]),
            p(b[0], WALL, b[1]),
            p(a[0], WALL, a[1]),
        ],
    }
}

fn main() {
    let minutes: u64 = std::env::args()
        .nth(1)
        .and_then(|m| m.parse().ok())
        .unwrap_or(10);
    let vr = match OpenVr::init() {
        Ok(v) => v,
        Err(e) => return eprintln!("OpenVR: {e}"),
    };
    let setup = match vr.chaperone_setup() {
        Ok(s) => s,
        Err(e) => return eprintln!("IVRChaperoneSetup: {e}"),
    };
    setup.revert();
    let before_bounds = setup.working_bounds();
    let before_size = setup.working_play_area_size();
    println!(
        "before: play area {before_size:?}, {} wall quads",
        before_bounds.len()
    );

    let (n, s, e, w) = (-HALF, HALF, HALF, -HALF);
    let huge = [
        wall([w, n], [e, n]),
        wall([e, n], [e, s]),
        wall([e, s], [w, s]),
        wall([w, s], [w, n]),
    ];
    let apply = || {
        setup.set_working_bounds(&huge);
        setup.set_working_play_area_size(2.0 * HALF, 2.0 * HALF);
        setup.show_preview(true);
    };
    apply();
    println!(
        "previewing a {0} x {0} m play area for {minutes} min",
        2.0 * HALF
    );
    println!(
        "working now: play area {:?}, {} wall quads",
        setup.working_play_area_size(),
        setup.working_bounds().len()
    );

    let end = Instant::now() + Duration::from_secs(minutes * 60);
    let mut last_note = Instant::now();
    while Instant::now() < end {
        std::thread::sleep(Duration::from_secs(2));
        // Something else (SteamVR, another app) may revert the working copy.
        if setup.working_bounds().len() != huge.len() {
            println!("working copy changed underneath us; re-applying");
            apply();
        }
        if last_note.elapsed() > Duration::from_secs(60) {
            println!(
                "still previewing ({} min left)",
                (end - Instant::now()).as_secs() / 60
            );
            last_note = Instant::now();
        }
    }
    setup.show_preview(false);
    setup.revert();
    println!("done: preview hidden, working copy reverted to the live room");
}
