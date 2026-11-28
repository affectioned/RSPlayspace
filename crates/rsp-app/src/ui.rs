//! The settings page (SteamVR dashboard tab). Same look as RSOverlay.

use egui::{Color32, RichText};
use rsp_core::engine::{Side, Status};
use rsp_core::settings::{OnRecenter, Pivot, Settings, TurnStyle};
use rsp_core::space::{wrap, Offset};

pub const BG_ROOT: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
pub const BG_CARD: Color32 = Color32::from_rgb(0x12, 0x12, 0x14);
pub const BG_RAISED: Color32 = Color32::from_rgb(0x1C, 0x1C, 0x1F);
pub const BG_HOVER: Color32 = Color32::from_rgb(0x27, 0x27, 0x2B);
pub const BG_ACTIVE: Color32 = Color32::from_rgb(0x32, 0x32, 0x37);
pub const STROKE_CARD: Color32 = Color32::from_rgb(0x25, 0x25, 0x29);
pub const FG_PRIMARY: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xF4);
pub const FG_MUTED: Color32 = Color32::from_rgb(0x9C, 0x9C, 0xA6);
pub const ACCENT: Color32 = Color32::from_rgb(0xE8, 0x8F, 0xA2);

pub fn install_style(ctx: &egui::Context) {
    let mut s = (*ctx.style()).clone();
    s.visuals = egui::Visuals::dark();
    s.visuals.override_text_color = Some(FG_PRIMARY);
    s.visuals.panel_fill = BG_ROOT;
    s.visuals.window_fill = BG_RAISED;
    s.visuals.extreme_bg_color = BG_RAISED;
    s.visuals.popup_shadow = egui::epaint::Shadow::NONE;
    s.visuals.window_shadow = egui::epaint::Shadow::NONE;
    s.visuals.selection.bg_fill = ACCENT.linear_multiply(0.55);
    s.visuals.selection.stroke = egui::Stroke::new(1.0_f32, ACCENT);
    s.visuals.widgets.noninteractive.bg_fill = BG_CARD;
    s.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, STROKE_CARD);
    for (w, fill) in [
        (&mut s.visuals.widgets.inactive, BG_RAISED),
        (&mut s.visuals.widgets.hovered, BG_HOVER),
        (&mut s.visuals.widgets.active, BG_ACTIVE),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = egui::Stroke::new(1.0_f32, STROKE_CARD);
        w.rounding = egui::Rounding::same(8.0);
        w.expansion = 0.0;
    }
    s.visuals.widgets.inactive.fg_stroke.color = FG_PRIMARY;
    // Lasers jitter: real hit targets, tooltips without holding still.
    s.spacing.interact_size = egui::vec2(44.0, 30.0);
    s.spacing.button_padding = egui::vec2(12.0, 6.0);
    s.spacing.item_spacing = egui::vec2(10.0, 8.0);
    s.spacing.slider_width = 220.0;
    s.interaction.show_tooltips_only_when_still = false;
    for (t, size) in [
        (egui::TextStyle::Body, 16.0),
        (egui::TextStyle::Button, 16.0),
        (egui::TextStyle::Small, 13.0),
        (egui::TextStyle::Heading, 22.0),
        (egui::TextStyle::Monospace, 15.0),
    ] {
        s.text_styles.insert(t, egui::FontId::proportional(size));
    }
    ctx.set_style(s);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Move,
    Turn,
    Floor,
    AutoTurn,
    Profiles,
}

impl Tab {
    const ALL: [Tab; 5] = [
        Tab::Move,
        Tab::Turn,
        Tab::Floor,
        Tab::AutoTurn,
        Tab::Profiles,
    ];
    fn label(self) -> &'static str {
        match self {
            Tab::Move => "Move",
            Tab::Turn => "Turn",
            Tab::Floor => "Floor",
            Tab::AutoTurn => "Auto-turn",
            Tab::Profiles => "Profiles",
        }
    }
}

/// Something the page asks the app to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    ResetOffset,
    SetOffset(Offset),
    FixFloor,
    UndoFloor,
    Recenter,
    ResetTurns,
    SaveProfile(String),
    LoadProfile(usize),
    DeleteProfile(usize),
    ImportOvras,
    StopOvrasAutolaunch,
}

#[derive(Default)]
pub struct Page {
    pub tab: Tab,
    profile_name: String,
}

/// What the page shows besides settings.
pub struct View<'a> {
    pub status: &'a Status,
    pub offset: Offset,
    pub measuring_floor: bool,
    pub headset: &'a str,
    pub self_recentering: bool,
    pub version: &'a str,
    /// OpenVR Advanced Settings: its settings file exists / SteamVR
    /// starts it (None = not installed in SteamVR).
    pub ovras_settings: bool,
    pub ovras_autolaunch: Option<bool>,
}

fn card(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(BG_CARD)
        .stroke(egui::Stroke::new(1.0_f32, STROKE_CARD))
        .rounding(egui::Rounding::same(12.0))
        .inner_margin(egui::Margin::same(16.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).size(18.0).strong());
            ui.add_space(4.0);
            body(ui);
        });
    ui.add_space(10.0);
}

/// Note where a control is (keyed by name), so scripted-input tests can
/// click it the way a laser would.
fn track(ui: &egui::Ui, name: impl Into<String>, r: egui::Response) -> egui::Response {
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::new(("hit", name.into())), r.rect));
    r
}

/// Where control `name` was drawn last frame.
#[cfg(test)]
pub fn hit_rect(ctx: &egui::Context, name: &str) -> Option<egui::Rect> {
    ctx.data(|d| d.get_temp(egui::Id::new(("hit", name.to_string()))))
}

fn hint(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).color(FG_MUTED).size(14.0));
}

impl Page {
    pub fn on(tab: Tab) -> Page {
        Page {
            tab,
            ..Default::default()
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, s: &mut Settings, v: &View) -> Vec<Action> {
        let mut out = Vec::new();
        egui::TopBottomPanel::top("head")
            .frame(
                egui::Frame::none()
                    .fill(BG_ROOT)
                    .inner_margin(egui::Margin::symmetric(20.0, 14.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("RSPlayspace")
                            .size(24.0)
                            .strong()
                            .color(ACCENT),
                    );
                    ui.add_space(12.0);
                    ui.label(RichText::new(status_line(v)).color(FG_MUTED));
                });
            });
        egui::SidePanel::left("tabs")
            .resizable(false)
            .exact_width(170.0)
            .frame(
                egui::Frame::none()
                    .fill(BG_ROOT)
                    .inner_margin(egui::Margin::symmetric(12.0, 4.0)),
            )
            .show(ctx, |ui| {
                for t in Tab::ALL {
                    let on = self.tab == t;
                    let b = egui::Button::new(RichText::new(t.label()).size(17.0).color(if on {
                        BG_ROOT
                    } else {
                        FG_PRIMARY
                    }))
                    .fill(if on { ACCENT } else { BG_CARD })
                    .min_size(egui::vec2(146.0, 42.0));
                    let r = ui.add(b);
                    if track(ui, t.label(), r).clicked() {
                        self.tab = t;
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.label(
                        RichText::new(format!("v{}", v.version))
                            .color(FG_MUTED)
                            .size(13.0),
                    );
                });
            });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(BG_ROOT)
                    .inner_margin(egui::Margin {
                        left: 8.0,
                        right: 20.0,
                        top: 4.0,
                        bottom: 12.0,
                    }),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    Tab::Move => move_tab(ui, s, v, &mut out),
                    Tab::Turn => turn_tab(ui, s, v, &mut out),
                    Tab::Floor => floor_tab(ui, s, v, &mut out),
                    Tab::AutoTurn => autoturn_tab(ui, s, v, &mut out),
                    Tab::Profiles => self.profiles_tab(ui, s, v, &mut out),
                });
            });
        out
    }

    fn profiles_tab(
        &mut self,
        ui: &mut egui::Ui,
        s: &mut Settings,
        v: &View,
        out: &mut Vec<Action>,
    ) {
        card(ui, "Save this offset", |ui| {
            ui.horizontal(|ui| {
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.profile_name)
                        .hint_text("Name")
                        .desired_width(260.0),
                );
                track(ui, "Name", r);
                let ok = !self.profile_name.trim().is_empty();
                let r = ui.add_enabled(ok, egui::Button::new("Save"));
                if track(ui, "Save", r).clicked() {
                    out.push(Action::SaveProfile(self.profile_name.trim().to_string()));
                    self.profile_name.clear();
                }
            });
            hint(ui, &format!("Now: {}", describe(&v.offset)));
        });
        card(ui, "Saved", |ui| {
            if s.offsets.profiles.is_empty() {
                hint(ui, "Nothing saved yet.");
            }
            for (i, p) in s.offsets.profiles.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&p.name).strong());
                    ui.label(RichText::new(describe(&p.offset)).color(FG_MUTED));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let r = ui.button("Delete");
                        if track(ui, format!("Delete {i}"), r).clicked() {
                            out.push(Action::DeleteProfile(i));
                        }
                        let r = ui.button("Load");
                        if track(ui, format!("Load {i}"), r).clicked() {
                            out.push(Action::LoadProfile(i));
                        }
                    });
                });
            }
        });
        card(ui, "At start", |ui| {
            ui.checkbox(
                &mut s.offsets.restore,
                "Put the last offset back when RSPlayspace starts",
            );
        });
        if v.ovras_settings || v.ovras_autolaunch.is_some() {
            card(ui, "Coming from OpenVR Advanced Settings", |ui| {
                if v.ovras_autolaunch == Some(true) {
                    ui.label(RichText::new("OpenVR Advanced Settings starts with SteamVR too. Both moving the playspace will fight.").color(ACCENT));
                    let r = ui.button("Don't start it with SteamVR");
                    if track(ui, "Stop OVRAS", r).clicked() {
                        out.push(Action::StopOvrasAutolaunch);
                    }
                }
                if v.ovras_settings {
                    hint(ui, "Its grab, turn and auto-turn settings and saved offsets were brought over the first time RSPlayspace started.");
                    let r = ui
                        .button("Import them again")
                        .on_hover_text("Saved offsets with the same name are kept");
                    if track(ui, "Import OVRAS", r).clicked() {
                        out.push(Action::ImportOvras);
                    }
                }
            });
        }
    }
}

fn status_line(v: &View) -> String {
    let st = v.status;
    if st.room_setup {
        return "Room setup is running: paused".into();
    }
    if !st.ready {
        return "Waiting for SteamVR's room setup…".into();
    }
    match st.grabbing {
        Some(Side::Left) => "Moving (left hand)".into(),
        Some(Side::Right) => "Moving (right hand)".into(),
        None if v.offset.is_zero() => "At the room setup's centre".into(),
        None => format!("Offset: {}", describe(&v.offset)),
    }
}

/// "0.30 m right, 1.20 m forward, 15° left".
pub fn describe(o: &Offset) -> String {
    if o.is_zero() {
        return "none".into();
    }
    let mut parts = Vec::new();
    let [x, y, z] = o.pos;
    let axis = |v: f32, pos: &str, neg: &str| {
        (v.abs() >= 0.005).then(|| format!("{:.2} m {}", v.abs(), if v > 0.0 { pos } else { neg }))
    };
    // The world moved by +x = you moved by -x.
    parts.extend(axis(-x, "right", "left"));
    parts.extend(axis(-y, "up", "down"));
    parts.extend(axis(-z, "back", "forward"));
    let deg = wrap(o.yaw).to_degrees();
    if deg.abs() >= 0.5 {
        parts.push(format!(
            "{:.0}° {}",
            deg.abs(),
            if deg > 0.0 { "turned" } else { "turned back" }
        ));
    }
    parts.join(", ")
}

fn move_tab(ui: &mut egui::Ui, s: &mut Settings, v: &View, out: &mut Vec<Action>) {
    card(ui, "Grab the world", |ui| {
        hint(ui, "Hold the grab button (B on Index, Y / B on Touch, menu on Vive) and pull the world around you.");
        ui.horizontal(|ui| {
            let r = ui.checkbox(&mut s.grab.left, "Left hand");
            track(ui, "Left hand", r);
            ui.checkbox(&mut s.grab.right, "Right hand");
        });
        ui.checkbox(
            &mut s.grab.turn_with_hand,
            "Turn the world with your wrist while grabbing",
        );
        ui.horizontal(|ui| {
            ui.label("Speed");
            ui.add(
                egui::Slider::new(&mut s.grab.speed, 0.25..=4.0)
                    .logarithmic(true)
                    .suffix("×"),
            );
        });
        ui.horizontal(|ui| {
            ui.label("Lock");
            ui.checkbox(&mut s.grab.lock_x, "Sideways");
            ui.checkbox(&mut s.grab.lock_y, "Height");
            ui.checkbox(&mut s.grab.lock_z, "Forward");
        });
        ui.checkbox(&mut s.grab.show_bounds, "Show the chaperone while moving");
    });
    card(ui, "Offset", |ui| {
        ui.label(describe(&v.offset));
        let mut o = v.offset;
        let mut changed = false;
        // Shown as where *you* went: right, up and forward are positive.
        for (i, name, sign) in [
            (0usize, "Sideways", -1.0f32),
            (1, "Height", -1.0),
            (2, "Forward", 1.0),
        ] {
            ui.horizontal(|ui| {
                ui.add_sized([90.0, 30.0], egui::Label::new(name));
                let mut val = sign * o.pos[i];
                if ui.button("−10 cm").clicked() {
                    val -= 0.1;
                    changed = true;
                }
                if ui
                    .add(
                        egui::DragValue::new(&mut val)
                            .speed(0.01)
                            .fixed_decimals(2)
                            .suffix(" m"),
                    )
                    .changed()
                {
                    changed = true;
                }
                if ui.button("+10 cm").clicked() {
                    val += 0.1;
                    changed = true;
                }
                o.pos[i] = sign * val;
            });
        }
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!v.offset.is_zero(), egui::Button::new("Reset offset"))
                .clicked()
            {
                out.push(Action::ResetOffset);
            }
            if ui
                .button("Recenter")
                .on_hover_text("SteamVR's own recenter")
                .clicked()
            {
                out.push(Action::Recenter);
            }
        });
        if changed {
            out.push(Action::SetOffset(o));
        }
    });
    card(ui, "When SteamVR recenters", |ui| {
        ui.horizontal(|ui| {
            ui.radio_value(&mut s.recenter.offsets, OnRecenter::Auto, "Automatic");
            ui.radio_value(
                &mut s.recenter.offsets,
                OnRecenter::Reset,
                "Reset the offset",
            );
            ui.radio_value(&mut s.recenter.offsets, OnRecenter::Keep, "Keep the offset");
        });
        let auto = if v.self_recentering {
            "keeps"
        } else {
            "resets"
        };
        hint(ui, &format!("Automatic {auto} it on this headset ({}). Headsets that recenter by themselves, like the Steam Frame, keep it.", if v.headset.is_empty() { "unknown" } else { v.headset }));
    });
}

fn turn_tab(ui: &mut egui::Ui, s: &mut Settings, v: &View, out: &mut Vec<Action>) {
    card(ui, "Turning", |ui| {
        ui.horizontal(|ui| {
            ui.label("Snap turn");
            ui.add(
                egui::Slider::new(&mut s.turn.snap_deg, 5.0..=180.0)
                    .step_by(5.0)
                    .suffix("°"),
            );
        });
        ui.horizontal(|ui| {
            ui.label("Smooth turn");
            ui.add(
                egui::Slider::new(&mut s.turn.smooth_dps, 10.0..=360.0)
                    .step_by(5.0)
                    .suffix("°/s"),
            );
        });
        ui.horizontal(|ui| {
            ui.label("Turn around");
            ui.radio_value(&mut s.turn.pivot, Pivot::Head, "You");
            ui.radio_value(&mut s.turn.pivot, Pivot::Center, "The playspace centre");
        });
        hint(ui, "Snap and smooth turn have no default buttons: bind them in SteamVR › Controller bindings › RSPlayspace.");
    });
    card(ui, "Turn by hand", |ui| {
        let mut o = v.offset;
        let mut deg = wrap(o.yaw).to_degrees();
        let mut changed = false;
        ui.horizontal(|ui| {
            if ui.button("−45°").clicked() {
                deg -= 45.0;
                changed = true;
            }
            changed |= ui
                .add(
                    egui::Slider::new(&mut deg, -180.0..=180.0)
                        .step_by(1.0)
                        .fixed_decimals(0)
                        .suffix("°"),
                )
                .changed();
            if ui.button("+45°").clicked() {
                deg += 45.0;
                changed = true;
            }
        });
        if changed {
            o.yaw = wrap(deg.to_radians());
            out.push(Action::SetOffset(o));
        }
    });
    card(ui, "Cable", |ui| {
        let t = v.status.turns;
        let dir = if t >= 0.0 { "left" } else { "right" };
        ui.label(RichText::new(format!("{:.1} turns {dir}", t.abs())).size(20.0));
        hint(
            ui,
            "How far you've physically turned since RSPlayspace started.",
        );
        if ui.button("Start counting from here").clicked() {
            out.push(Action::ResetTurns);
        }
    });
}

fn floor_tab(ui: &mut egui::Ui, s: &mut Settings, v: &View, out: &mut Vec<Action>) {
    card(ui, "Fix floor", |ui| {
        hint(ui, "Put one controller on the floor, hold the other up, then press Fix floor. Keep them still for a moment. This changes your room setup's floor for every app.");
        ui.horizontal(|ui| {
            let b = egui::Button::new(if v.measuring_floor {
                "Measuring…"
            } else {
                "Fix floor"
            });
            if ui
                .add_enabled(!v.measuring_floor && v.status.ready, b)
                .clicked()
            {
                out.push(Action::FixFloor);
            }
            if let Some(dy) = s.floor.last_fix {
                if ui
                    .button(format!("Undo ({:+.1} cm)", -dy * 100.0))
                    .on_hover_text("Puts back the room setup from before the first fix")
                    .clicked()
                {
                    out.push(Action::UndoFloor);
                }
            }
        });
        if !v.status.note.is_empty() {
            ui.label(RichText::new(&v.status.note).color(ACCENT));
        }
    });
}

fn autoturn_tab(ui: &mut egui::Ui, s: &mut Settings, _v: &View, _out: &mut [Action]) {
    let a = &mut s.autoturn;
    card(ui, "Auto-turn", |ui| {
        ui.checkbox(&mut a.enabled, "Turn the world when I walk up to a wall");
        hint(ui, "Keep walking \"forward\" in the game and you'll walk along the wall in your room. It turns the way that untwists your cable when you're facing the wall.");
        ui.horizontal(|ui| {
            ui.label("Turn when a wall is");
            ui.add(
                egui::Slider::new(&mut a.distance, 0.1..=1.0)
                    .step_by(0.05)
                    .suffix(" m"),
            );
        });
        ui.horizontal(|ui| {
            ui.label("Style");
            ui.radio_value(&mut a.style, TurnStyle::Smooth, "Smooth");
            ui.radio_value(&mut a.style, TurnStyle::Snap, "Snap");
        });
        if a.style == TurnStyle::Smooth {
            ui.horizontal(|ui| {
                ui.label("Speed");
                ui.add(
                    egui::Slider::new(&mut a.speed_dps, 45.0..=900.0)
                        .step_by(15.0)
                        .suffix("°/s"),
                );
            });
        }
        ui.horizontal(|ui| {
            ui.label("Untwist after");
            ui.add(
                egui::Slider::new(&mut a.untangle_turns, 0.5..=5.0)
                    .step_by(0.5)
                    .suffix(" turns"),
            );
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_read_from_where_you_are() {
        assert_eq!(describe(&Offset::ZERO), "none");
        let o = Offset {
            pos: [-0.3, 0.0, 1.2],
            yaw: 0.0,
        };
        assert_eq!(describe(&o), "0.30 m right, 1.20 m forward");
    }

    #[test]
    fn every_tab_renders() {
        let ctx = egui::Context::default();
        install_style(&ctx);
        let mut page = Page::default();
        let mut s = Settings::default();
        s.offsets.profiles.push(rsp_core::settings::Profile {
            name: "desk".into(),
            offset: Offset {
                pos: [0.1, 0.0, 0.0],
                yaw: 0.0,
            },
        });
        let status = Status::default();
        for t in Tab::ALL {
            page.tab = t;
            let v = View {
                status: &status,
                offset: Offset::ZERO,
                measuring_floor: false,
                headset: "index",
                self_recentering: false,
                version: "0.1.0",
                ovras_settings: true,
                ovras_autolaunch: Some(true),
            };
            let _ = ctx.run(Default::default(), |c| {
                page.show(c, &mut s, &v);
            });
        }
    }

    /// The dashboard tab driven like SteamVR's laser mouse: real egui
    /// frames, pointer moves and clicks at the controls' drawn spots.
    mod laser {
        use super::*;

        /// The dashboard's size in points (1500 × 900 px at 1.5).
        const SCREEN: egui::Vec2 = egui::vec2(1000.0, 600.0);

        struct Rig {
            ctx: egui::Context,
            page: Page,
            s: Settings,
            status: Status,
            ovras_autolaunch: Option<bool>,
            t: f64,
        }

        impl Rig {
            fn new() -> Rig {
                let ctx = egui::Context::default();
                install_style(&ctx);
                let mut r = Rig {
                    ctx,
                    page: Page::default(),
                    s: Settings::default(),
                    status: Status::default(),
                    ovras_autolaunch: Some(true),
                    t: 0.0,
                };
                r.frame(vec![]);
                r
            }

            fn frame(&mut self, events: Vec<egui::Event>) -> Vec<Action> {
                self.t += 1.0 / 60.0;
                let raw = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
                    time: Some(self.t),
                    events,
                    ..Default::default()
                };
                let v = View {
                    status: &self.status,
                    offset: Offset::ZERO,
                    measuring_floor: false,
                    headset: "index",
                    self_recentering: false,
                    version: "0.1.0",
                    ovras_settings: true,
                    ovras_autolaunch: self.ovras_autolaunch,
                };
                let (page, s) = (&mut self.page, &mut self.s);
                let mut out = Vec::new();
                let _ = self.ctx.run(raw, |c| out = page.show(c, s, &v));
                out
            }

            /// Point at control `name` and pull the trigger (down, up).
            fn click(&mut self, name: &str) -> Vec<Action> {
                let r =
                    hit_rect(&self.ctx, name).unwrap_or_else(|| panic!("{name} isn't on screen"));
                let pos = r.center();
                let btn = |pressed| egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                };
                let mut out = self.frame(vec![egui::Event::PointerMoved(pos)]);
                out.extend(self.frame(vec![btn(true)]));
                out.extend(self.frame(vec![btn(false)]));
                out.extend(self.frame(vec![]));
                out
            }
        }

        #[test]
        fn tabs_switch_pages() {
            let mut r = Rig::new();
            assert_eq!(r.page.tab, Tab::Move);
            r.click("Profiles");
            assert_eq!(r.page.tab, Tab::Profiles);
            r.click("Floor");
            assert_eq!(r.page.tab, Tab::Floor);
        }

        #[test]
        fn a_checkbox_changes_the_setting() {
            let mut r = Rig::new();
            assert!(r.s.grab.left);
            r.click("Left hand");
            assert!(!r.s.grab.left);
            r.click("Left hand");
            assert!(r.s.grab.left);
        }

        #[test]
        fn saving_a_profile_takes_the_typed_name() {
            let mut r = Rig::new();
            r.click("Profiles");
            // Save is disabled until there's a name.
            assert!(r.click("Save").is_empty());
            r.click("Name");
            r.frame(vec![egui::Event::Text("Desk ".into())]);
            let acts = r.click("Save");
            assert_eq!(acts, vec![Action::SaveProfile("Desk".into())]);
        }

        #[test]
        fn saved_profiles_load_and_delete_by_row() {
            let mut r = Rig::new();
            for n in ["A", "B"] {
                r.s.offsets.profiles.push(rsp_core::settings::Profile {
                    name: n.into(),
                    offset: Offset::ZERO,
                });
            }
            r.click("Profiles");
            assert_eq!(r.click("Load 1"), vec![Action::LoadProfile(1)]);
            assert_eq!(r.click("Delete 0"), vec![Action::DeleteProfile(0)]);
        }

        #[test]
        fn ovras_buttons_ask_the_app() {
            let mut r = Rig::new();
            r.click("Profiles");
            assert_eq!(r.click("Stop OVRAS"), vec![Action::StopOvrasAutolaunch]);
            assert_eq!(r.click("Import OVRAS"), vec![Action::ImportOvras]);
            // Once it no longer auto-starts, the warning and its button go.
            r.ovras_autolaunch = Some(false);
            r.frame(vec![]);
            r.ctx.data_mut(|d| {
                d.remove::<egui::Rect>(egui::Id::new(("hit", "Stop OVRAS".to_string())))
            });
            r.frame(vec![]);
            assert!(hit_rect(&r.ctx, "Stop OVRAS").is_none());
        }
    }
}
