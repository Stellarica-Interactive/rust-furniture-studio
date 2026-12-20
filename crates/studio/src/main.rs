mod boards;
mod layout;
mod preview;
use eframe::egui::{self, *};
use geometry::{Vec2 as V2, Vec3};
use manufacturing::{Plan, plan};
use model::*;
use renderer::{Camera, Scene};
use rfd::FileDialog;
const TEAL: Color32 = Color32::from_rgb(12, 104, 96);
const INK: Color32 = Color32::from_rgb(27, 48, 57);

fn handle_controls(ui: &mut Ui, handle: &mut Handle) {
    ui.horizontal(|ui| {
        ui.label("Style");
        ComboBox::from_id_salt("style")
            .selected_text(handle.style.label())
            .show_ui(ui, |ui| {
                for style in [
                    PullStyle::Square,
                    PullStyle::Round,
                    PullStyle::TBar,
                    PullStyle::Bridge,
                    PullStyle::Deco,
                ] {
                    ui.selectable_value(&mut handle.style, style, style.label());
                }
            });
    });
    ui.horizontal_wrapped(|ui| {
        for finish in [Metal::Brass, Metal::Nickel, Metal::Black] {
            ui.selectable_value(&mut handle.finish, finish, format!("{finish:?}"));
        }
    });
    if handle.style.two_bolts() || handle.style == PullStyle::TBar {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut handle.horizontal, false, "Vertical");
            ui.selectable_value(&mut handle.horizontal, true, "Horizontal");
        });
    }
    if handle.style.two_bolts() {
        ui.horizontal(|ui| {
            ui.label("Bolt centres");
            ComboBox::from_id_salt("pitch")
                .selected_text(format!("{} mm", handle.pitch))
                .show_ui(ui, |ui| {
                    for pitch in [32, 64, 96, 128, 160, 192, 256, 320, 480, 640] {
                        ui.selectable_value(&mut handle.pitch, mm(pitch), format!("{pitch} mm"));
                    }
                });
        });
    }
}

fn main() -> eframe::Result {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .init();
    eframe::run_native(
        "Furniture Studio",
        eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_inner_size([1280., 820.])
                .with_min_inner_size([940., 650.]),
            ..Default::default()
        },
        Box::new(|cc| {
            let mut style = Visuals::light();
            style.panel_fill = Color32::from_rgb(248, 250, 249);
            style.selection.bg_fill = Color32::from_rgb(184, 226, 217);
            style.selection.stroke = Stroke::new(1., TEAL);
            style.override_text_color = Some(INK);
            cc.egui_ctx.set_visuals(style);
            Ok(Box::new(Studio::new(Project::living_room())))
        }),
    )
}
#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Design,
    Cutting,
    Build,
}
#[derive(Default)]
struct Swing {
    degrees: f32,
    target: Option<f32>,
    repeat: bool,
}
impl Swing {
    fn controls(&mut self, ui: &mut Ui, dt: f32, limit: u8) {
        let max = f32::from(limit);
        self.degrees = self.degrees.min(max);
        self.target = self.target.map(|t| t.min(max));
        ui.horizontal_wrapped(|ui| {
            ui.strong("Doors");
            for (name, end) in [("Open", max), ("Close", 0.)] {
                if ui.button(name).clicked() {
                    self.repeat = false;
                    self.target = Some(end)
                }
            }
            if ui.toggle_value(&mut self.repeat, "Loop").changed() {
                self.target = self
                    .repeat
                    .then_some(if self.degrees >= max { 0. } else { max });
            }
            if ui
                .add(Slider::new(&mut self.degrees, 0.0..=max).suffix("°"))
                .changed()
            {
                self.target = None;
                self.repeat = false;
            }
        });
        if limit < 90 {
            ui.small(format!(
                "Opens to {limit}° for handle clearance at a shared divider."
            ));
        }
        if let Some(end) = self.target {
            let left = end - self.degrees;
            let rate = 35. + 95. * (self.degrees * 2.).to_radians().sin();
            let step = rate * dt;
            if left.abs() <= step {
                self.degrees = end;
                self.target = self.repeat.then_some(max - end);
            } else {
                self.degrees += step * left.signum();
            }
            ui.ctx().request_repaint();
        }
    }
}
struct Studio {
    inspection: preview::Inspection,
    picker: boards::Picker,
    editor: layout::Editor,
    other: Option<Project>,
    p: Project,
    job: Result<Plan, String>,
    camera: Camera,
    selected: Option<usize>,
    hidden: [bool; MAX_PARTS],
    ghost: [bool; MAX_PARTS],
    mode: Mode,
    wire: bool,
    dims: bool,
    swing: Swing,
    explode: bool,
    amount: f32,
    step: usize,
    progress: f32,
    playing: bool,
    sheet: usize,
    status: String,
}
fn heading(ui: &mut Ui, title: &str) {
    ui.add_space(12.);
    ui.label(RichText::new(title).color(TEAL).strong().size(12.));
    ui.add_space(4.);
}
fn dimension(ui: &mut Ui, name: &str, v: &mut Um) {
    ui.label(name);
    ui.add(
        DragValue::new(&mut v.0)
            .speed(100.)
            .range(0..=6000000)
            .custom_formatter(|n, _| Um(n as i64).to_string())
            .custom_parser(|s| {
                let (a, b) = s.trim().split_once('.').unwrap_or((s.trim(), ""));
                if b.len() > 3 || !b.bytes().all(|c| c.is_ascii_digit()) {
                    return None;
                }
                let whole = a.parse::<u32>().ok()?;
                Some(f64::from(whole) * 1000. + f64::from(format!("{b:0<3}").parse::<u32>().ok()?))
            })
            .suffix(" mm"),
    );
    ui.end_row();
}
impl Studio {
    fn new(p: Project) -> Self {
        Self {
            inspection: Default::default(),
            picker: Default::default(),
            editor: Default::default(),
            other: None,
            job: plan(&p),
            camera: if p.cabinet.is_some() {
                Camera {
                    yaw: 0.28,
                    pitch: 0.14,
                    zoom: 1.28,
                    ortho: true,
                }
            } else {
                Camera::default()
            },
            p,
            selected: None,
            hidden: [false; MAX_PARTS],
            ghost: [false; MAX_PARTS],
            mode: Mode::Design,
            wire: false,
            dims: true,
            swing: Swing::default(),
            explode: false,
            amount: 0.,
            step: 0,
            progress: 0.,
            playing: false,
            sheet: 0,
            status: String::new(),
        }
    }
    fn toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            ui.add_space(10.);
            ui.label(
                RichText::new("Furniture Studio")
                    .size(19.)
                    .strong()
                    .color(TEAL),
            );
            ui.separator();
            for (mode, label) in [
                (Mode::Design, "Design"),
                (Mode::Cutting, "Sheet layout"),
                (Mode::Build, "Assembly"),
            ] {
                if ui.selectable_value(&mut self.mode, mode, label).changed() {
                    self.playing = false;
                    self.progress = 0.;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(10.);
                if ui
                    .add_enabled(
                        self.job.is_ok(),
                        Button::new(RichText::new("Export workshop files").color(Color32::WHITE))
                            .fill(TEAL),
                    )
                    .clicked()
                    && let Some(dir) = FileDialog::new()
                        .set_title("Choose parent folder for a new workshop packet")
                        .pick_folder()
                    && let Ok(a) = &self.job
                {
                    let mut path = dir.join(self.p.title());
                    let mut i = 1;
                    while path.exists() {
                        i += 1;
                        path = dir.join(format!("{} {i}", self.p.title()))
                    }
                    self.status = match exchange::export(&path, a) {
                        Ok(()) => format!("Exported to {}", path.display()),
                        Err(e) => format!("Export failed: {e}"),
                    };
                }
                if ui
                    .add_enabled(self.job.is_ok(), Button::new("Save as…"))
                    .clicked()
                    && let Some(path) = FileDialog::new()
                        .add_filter("Project", &["json"])
                        .set_file_name(if self.p.cabinet.is_some() {
                            "cabinet.json"
                        } else {
                            "stand.json"
                        })
                        .save_file()
                {
                    self.status = match exchange::save(&path, &self.p) {
                        Ok(()) => format!("Saved {}", path.display()),
                        Err(e) => e.to_string(),
                    };
                }
                if ui.button("Open…").clicked()
                    && let Some(path) = FileDialog::new()
                        .add_filter("Project", &["json"])
                        .pick_file()
                {
                    match exchange::load(&path) {
                        Ok(p) => *self = Self::new(p),
                        Err(e) => self.status = format!("Open failed: {e}"),
                    }
                }
            });
        });
    }
    fn properties(&mut self, ui: &mut Ui) {
        let mut cabinet = self.p.cabinet.is_some();
        ui.horizontal(|ui| {
            ui.selectable_value(&mut cabinet, true, "Living room cabinet");
            ui.selectable_value(&mut cabinet, false, "TV stand");
        });
        if cabinet != self.p.cabinet.is_some() {
            let next = self.other.take().unwrap_or_else(|| {
                if cabinet {
                    Project::living_room()
                } else {
                    Project::default()
                }
            });
            let mut studio = Self::new(next);
            studio.other = Some(self.p.clone());
            *self = studio;
        }
        let mut old = self.p.clone();
        let p = &mut self.p;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.picker.open, false, "Layout");
            if ui
                .selectable_value(&mut self.picker.open, true, "Materials & thickness")
                .clicked()
            {
                self.editor.large = false;
            }
        });
        if self.picker.open {
            self.picker.show(ui, p);
        } else {
            if cabinet {
                self.editor.controls(ui, p);
            }
            heading(ui, "DIMENSIONS");
            Grid::new("size")
                .min_col_width(102.)
                .spacing([8., 7.])
                .show(ui, |ui| {
                    dimension(ui, "Width", &mut p.width);
                    dimension(ui, "Height", &mut p.height);
                    dimension(ui, "Depth", &mut p.depth);
                    if !cabinet {
                        ui.label("Bays");
                        ui.add(Slider::new(&mut p.bays, 1..=6));
                        ui.end_row();
                    }
                    if p.boards.is_empty() {
                        dimension(ui, "Plywood", &mut p.thickness);
                    }
                });
            if p.boards.is_empty() {
                heading(ui, "VENEER");
                ui.horizontal(|ui| {
                    for f in [Finish::Oak, Finish::Walnut, Finish::Birch, Finish::Ivory] {
                        ui.selectable_value(&mut p.finish, f, format!("{f:?}"));
                    }
                });
            }
            if !cabinet {
                heading(ui, "DOORS   /   HINGE SIDE");
                let bays = p.bays as usize;
                p.doors[bays..].fill(None);
                ui.horizontal(|ui| {
                    if ui.button("Add all doors").clicked() {
                        for (i, d) in p.doors[..bays].iter_mut().enumerate() {
                            *d = Some(if i * 2 < bays {
                                Hand::Left
                            } else {
                                Hand::Right
                            });
                        }
                    }
                    if ui.button("Remove all").clicked() {
                        p.doors.fill(None)
                    }
                });
                for (i, d) in p.doors[..bays].iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!("Bay {}", i + 1));
                        ui.selectable_value(d, None, "None");
                        ui.selectable_value(d, Some(Hand::Left), "Left");
                        ui.selectable_value(d, Some(Hand::Right), "Right");
                    });
                }
            }
            if cabinet || p.doors.iter().any(Option::is_some) {
                heading(ui, "DOOR HANDLES");
                ui.push_id("default handle", |ui| handle_controls(ui, &mut p.handle));
                heading(ui, "ART DECO   /   BRASS");
                ui.horizontal_wrapped(|ui| {
                    for style in [
                        Ornament::Plain,
                        Ornament::Sunburst,
                        Ornament::Chevron,
                        Ornament::Skyline,
                    ] {
                        ui.selectable_value(&mut p.ornament, style, format!("{style:?}"));
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Door kit");
                    ui.add(DragValue::new(&mut p.kit_cents).suffix(" cents"));
                });
                ui.small("All hinges, pull and fixings per door.");
                if let Some(c) = &mut p.cabinet {
                    ui.horizontal(|ui| {
                        ui.label("Per bracket");
                        ui.add(DragValue::new(&mut c.bracket_cents).suffix(" cents"));
                    });
                }
            }
        }
        heading(ui, "PLANNING SHEET");
        Grid::new("stock")
            .min_col_width(102.)
            .spacing([8., 7.])
            .show(ui, |ui| {
                dimension(ui, "Along grain", &mut p.sheet[0]);
                dimension(ui, "Across grain", &mut p.sheet[1]);
                dimension(ui, "Saw kerf", &mut p.kerf);
            });
        if p.thickness != old.thickness || p.finish != old.finish || p.sheet != old.sheet {
            if old.supplier == "Local" && old.sku.starts_with("PLY-") {
                p.sku = format!("PLY-{:?}-{}", p.finish, p.thickness).to_uppercase();
            } else {
                p.sku.clear();
            }
        }
        heading(ui, "PURCHASING");
        ui.set_max_width(235.);
        let local = p.boards.is_empty()
            || p.board(model::Group::Case).decor == Decor::Local
            || p.boards.values().any(|b| b.decor == Decor::Local);
        if local {
            if p.boards.is_empty()
                && ui.button("Import supplier quote…").clicked()
                && let Some(path) = FileDialog::new()
                    .add_filter("Supplier offer", &["json"])
                    .pick_file()
            {
                match exchange::apply_offer(&path, p) {
                    Ok(updated) => *p = updated,
                    Err(e) => self.status = format!("Offer rejected: {e}"),
                }
            }
            ui.label("Supplier");
            ui.text_edit_singleline(&mut p.supplier);
            ui.label("Stock code");
            ui.text_edit_singleline(&mut p.sku);
        }
        Grid::new("prices").min_col_width(102.).show(ui, |ui| {
            if local {
                ui.label("Per sheet");
                ui.add(DragValue::new(&mut p.sheet_cents).suffix(" cents"));
                ui.end_row();
            }
            ui.label("Per screw");
            ui.add(DragValue::new(&mut p.screw_cents).suffix(" cents"));
            ui.end_row();
        });
        if old != *p {
            // Hardware edits preserve the camera, selected opening and swing angle.
            if let (Some(before), Some(after)) = (&mut old.cabinet, &p.cabinet) {
                for (prev, now) in before.cells.iter_mut().zip(&after.cells) {
                    prev.handle = now.handle;
                }
            }
            self.job = plan(p);
            self.selected = None;
            self.step = 0;
            self.sheet = 0;
            self.playing = false;
            self.status.clear();
            if old.bays != p.bays
                || old.doors != p.doors
                || old.cabinet != p.cabinet
                || old.sheet != p.sheet
                || old.board(model::Group::Back) != p.board(model::Group::Back)
            {
                self.inspection = Default::default();
                self.swing = Swing::default();
                self.hidden.fill(false);
                self.ghost.fill(false);
            }
        }
        if let Ok(a) = &self.job {
            heading(
                ui,
                if a.quote.pending {
                    "PRICED SUBTOTAL · QUOTES PENDING"
                } else {
                    "ORDER ESTIMATE"
                },
            );
            for (i, item) in a.quote.items.iter().enumerate() {
                ui.strong(format!("M{} · {}", i + 1, item.stock.description));
                ui.small(format!(
                    "{:.3} m² · {}",
                    item.area_um2 as f64 / 1e12,
                    item.price()
                ));
            }
            for note in &a.quote.notes {
                ui.small(note);
            }
            ui.label(format!(
                "{} sheets    /    {} screws",
                a.layout.sheets, a.screws
            ));
            ui.label(
                RichText::new(format!(
                    "€{}.{:02}",
                    a.quote.cents / 100,
                    a.quote.cents % 100
                ))
                .strong()
                .size(23.),
            );
            ui.small("Offline estimate · Check rates and stock. Delivery excluded.");
        }
    }
    fn parts(&mut self, ui: &mut Ui) {
        let Ok(a) = &self.job else { return };
        ui.heading("Cut list");
        ui.small("Grain × cross   /   mm");
        for (i, b) in a.parts.iter().enumerate() {
            let [w, h] = b.blank();
            ui.add_space(6.);
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(self.selected == Some(i), &b.name)
                    .clicked()
                {
                    self.selected = Some(i);
                    if let Some(v) = a.layout.placements.iter().find(|v| v.part == i) {
                        self.sheet = v.sheet
                    }
                }
                if self.mode == Mode::Design {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.toggle_value(&mut self.hidden[i], "Hide");
                        ui.toggle_value(&mut self.ghost[i], "Fade");
                    });
                }
            });
            ui.monospace(format!("{w} × {h}"));
            let stock = a.stock(i);
            ui.small(format!("M{} · {}", a.stock_ids[i] + 1, stock.description));
        }
        heading(ui, "HARDWARE");
        ui.label(format!("{} × {}", a.screws, manufacturing::FASTENER));
        if a.kits > 0 {
            ui.label(format!("{} face hinges  ·  {} pulls", a.hinges, a.kits));
        }
        if a.brackets > 0 {
            ui.label(format!("{} angle brackets", a.brackets));
        }
        if let Some(i) = self.selected {
            heading(ui, "JOINTS");
            for step in &a.graph.steps {
                if step.part == i
                    && let Some(f) = &step.fittings
                {
                    ui.label(format!(
                        "{:?} hinge centres at {} mm from door bottom",
                        f.hand,
                        f.stations
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
                for j in &step.joints {
                    if j.through == i || j.into == i {
                        ui.label(format!(
                            "{:?}   /   {} → {}",
                            j.face, a.parts[j.through].name, a.parts[j.into].name
                        ));
                        for [x, y] in &j.holes {
                            ui.monospace(format!("{x}, {y}"));
                        }
                    }
                }
            }
            ui.small("X from cabinet left. Offset from front, or up from back panel bottom.");
        }
    }
    fn sheets(&mut self, ui: &mut Ui) {
        let Ok(a) = &self.job else { return };
        ui.horizontal_wrapped(|ui| {
            ui.strong("Sheet");
            for i in 0..a.layout.sheets {
                ui.selectable_value(&mut self.sheet, i, (i + 1).to_string());
            }
        });
        ui.strong(&a.sheet_stock(self.sheet).description);
        ui.label(format!(
            "Grain →    /    {:.3} m² unused incl. kerf across all sheets",
            a.layout.waste_um2 as f64 / 1e12
        ));
        let [w, h] = self.p.sheet.map(|v| v.0 as f32);
        let r = ui.available_rect_before_wrap().shrink(18.);
        let scale = (r.width() / w).min(r.height() / h).max(0.);
        let sheet = Rect::from_center_size(r.center(), vec2(w, h) * scale);
        ui.painter().rect_filled(sheet, 0., Color32::from_gray(202));
        for v in a.layout.placements.iter().filter(|v| v.sheet == self.sheet) {
            let b = &a.parts[v.part];
            let [l, d] = b.blank();
            let r = Rect::from_min_size(
                sheet.min + vec2(v.x.0 as f32, v.y.0 as f32) * scale,
                vec2(l.0 as f32, d.0 as f32) * scale,
            );
            if ui
                .interact(r, Id::unique(("sheet", v.part)), Sense::click())
                .on_hover_text(format!("{l} × {d} mm at {}, {}", v.x, v.y))
                .clicked()
            {
                self.selected = Some(v.part)
            }
            ui.painter().rect_filled(
                r.shrink(0.6),
                1.,
                if self.selected == Some(v.part) {
                    TEAL
                } else {
                    INK
                },
            );
            if r.width() > 54. && r.height() > 16. {
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    &b.name,
                    FontId::proportional(12.),
                    Color32::WHITE,
                );
            }
        }
    }
}
impl eframe::App for Studio {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        ui.spacing_mut().interact_size.y = 26.;
        egui::Panel::top("tools")
            .exact_size(54.)
            .show(ui, |ui| self.toolbar(ui));
        egui::Panel::bottom("status").exact_size(30.).show(ui,|ui|{ui.horizontal_centered(|ui|{
 if self.status.is_empty(){ui.small("LOCAL    /    Millimetres      •      Drag to orbit      •      Scroll to zoom      •      Click a panel to inspect");}else{ui.label(&self.status);}
 });});
        egui::Panel::left("settings")
            .exact_size(if self.picker.open { 320. } else { 267. })
            .show(ui, |ui| {
                ScrollArea::vertical().show(ui, |ui| self.properties(ui))
            });
        egui::Panel::right("parts").exact_size(232.).show(ui, |ui| {
            ScrollArea::vertical().show(ui, |ui| self.parts(ui))
        });
        CentralPanel::default().show(ui, |ui| {
            if self.editor.large && self.mode == Mode::Design {
                ui.horizontal(|ui| {
                    ui.heading("Compartments");
                    if ui.button("Return to 3D").clicked() {
                        self.editor.large = false;
                    }
                });
                ui.label("Select an opening. Shift-click the opposite corner to merge.");
                if let Err(e) = &self.job {
                    ui.colored_label(Color32::DARK_RED, e);
                }
                self.editor.elevation(ui, &self.p, true);
            } else if let Err(e) = &self.job {
                ui.heading("Check the design");
                ui.colored_label(Color32::DARK_RED, e);
            } else if self.mode == Mode::Cutting {
                self.sheets(ui)
            } else {
                self.preview(ui, frame)
            }
        });
    }
}
