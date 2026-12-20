use eframe::egui::{self, *};
use geometry::{Vec2 as V2, Vec3};
use manufacturing::{Plan, plan};
use model::*;
use renderer::{Camera, Scene};
use rfd::FileDialog;
const TEAL: Color32 = Color32::from_rgb(12, 104, 96);
const INK: Color32 = Color32::from_rgb(27, 48, 57);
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
            Ok(Box::new(Studio::new(Project::default())))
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
    fn controls(&mut self, ui: &mut Ui, dt: f32) {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Doors");
            for (name, end) in [("Open", 90.), ("Close", 0.)] {
                if ui.button(name).clicked() {
                    self.repeat = false;
                    self.target = Some(end)
                }
            }
            if ui.toggle_value(&mut self.repeat, "Loop").changed() {
                self.target = self
                    .repeat
                    .then_some(if self.degrees >= 90. { 0. } else { 90. });
            }
            if ui
                .add(Slider::new(&mut self.degrees, 0.0..=90.0).suffix("°"))
                .changed()
            {
                self.target = None;
                self.repeat = false;
            }
        });
        if let Some(end) = self.target {
            let left = end - self.degrees;
            let rate = 35. + 95. * (self.degrees * 2.).to_radians().sin();
            let step = rate * dt;
            if left.abs() <= step {
                self.degrees = end;
                self.target = self.repeat.then_some(90. - end);
            } else {
                self.degrees += step * left.signum();
            }
            ui.ctx().request_repaint();
        }
    }
}
struct Studio {
    p: Project,
    job: Result<Plan, String>,
    camera: Camera,
    selected: Option<usize>,
    hidden: [bool; 16],
    ghost: [bool; 16],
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
            job: plan(&p),
            p,
            camera: Camera::default(),
            selected: None,
            hidden: [false; 16],
            ghost: [false; 16],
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
                    let mut path = dir.join("TV stand");
                    let mut i = 1;
                    while path.exists() {
                        i += 1;
                        path = dir.join(format!("TV stand {i}"))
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
                        .set_file_name("stand.json")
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
        let old = self.p.clone();
        let p = &mut self.p;
        ui.heading("TV stand");
        heading(ui, "DIMENSIONS");
        Grid::new("size")
            .min_col_width(102.)
            .spacing([8., 7.])
            .show(ui, |ui| {
                dimension(ui, "Width", &mut p.width);
                dimension(ui, "Height", &mut p.height);
                dimension(ui, "Depth", &mut p.depth);
                ui.label("Bays");
                ui.add(Slider::new(&mut p.bays, 1..=6));
                ui.end_row();
                dimension(ui, "Plywood", &mut p.thickness);
            });
        heading(ui, "VENEER");
        ui.horizontal(|ui| {
            for f in [Finish::Oak, Finish::Walnut, Finish::Birch] {
                ui.selectable_value(&mut p.finish, f, format!("{f:?}"));
            }
        });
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
        if p.doors.iter().any(Option::is_some) {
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
            ui.small("Two hinges, pull and fixings per door.");
        }
        heading(ui, "SHEET STOCK");
        Grid::new("stock")
            .min_col_width(102.)
            .spacing([8., 7.])
            .show(ui, |ui| {
                dimension(ui, "Along grain", &mut p.sheet[0]);
                dimension(ui, "Across grain", &mut p.sheet[1]);
                dimension(ui, "Saw kerf", &mut p.kerf);
            });
        if p.thickness != old.thickness || p.finish != old.finish || p.sheet != old.sheet {
            if old.supplier == "Local"
                && (old.sku == format!("PLY-{:?}-{}", old.finish, old.thickness).to_uppercase()
                    || old.sku == "PLY-OAK-18")
            {
                p.sku = format!("PLY-{:?}-{}", p.finish, p.thickness).to_uppercase();
            } else {
                p.sku.clear();
            }
        }
        heading(ui, "PURCHASING");
        ui.set_max_width(235.);
        if ui.button("Import supplier quote…").clicked()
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
        Grid::new("prices").min_col_width(102.).show(ui, |ui| {
            ui.label("Per sheet");
            ui.add(DragValue::new(&mut p.sheet_cents).suffix(" cents"));
            ui.end_row();
            ui.label("Per screw");
            ui.add(DragValue::new(&mut p.screw_cents).suffix(" cents"));
            ui.end_row();
        });
        if old != *p {
            self.job = plan(p);
            self.selected = None;
            self.step = 0;
            self.sheet = 0;
            self.playing = false;
            self.status.clear();
            if old.bays != p.bays || old.doors != p.doors {
                self.swing = Swing::default();
                self.hidden.fill(false);
                self.ghost.fill(false);
            }
        }
        if let Ok(a) = &self.job {
            heading(ui, "ORDER ESTIMATE");
            ui.label(format!(
                "{} sheets    /    {} screws",
                a.layout.sheets, a.screws
            ));
            ui.label(
                RichText::new(format!(
                    "{}.{:02}",
                    a.quote.cents / 100,
                    a.quote.cents % 100
                ))
                .strong()
                .size(23.),
            );
            ui.small("Sample prices. Confirm stock and rates.");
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
        }
        heading(ui, "HARDWARE");
        ui.label(format!("{} × {}", a.screws, manufacturing::FASTENER));
        if a.kits > 0 {
            ui.label(format!("{} face hinges  ·  {} pulls", 2 * a.kits, a.kits));
        }
        if let Some(i) = self.selected {
            heading(ui, "JOINTS");
            for step in &a.graph.steps {
                if step.part == i
                    && let Some(f) = &step.fittings
                {
                    ui.label(format!(
                        "{:?} hinge centres at {} and {} mm from door bottom",
                        f.hand, f.stations[0], f.stations[1]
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
            ui.small("X from cabinet left. Offset from front, or up from base on rear.");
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
    fn preview(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        let Ok(a) = &self.job else { return };
        let build = self.mode == Mode::Build;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Fit").clicked() {
                self.camera = Camera::default()
            }
            if ui.button("Front").clicked() {
                self.camera = Camera {
                    yaw: 0.,
                    pitch: 0.,
                    zoom: 1.,
                    ortho: true,
                }
            }
            ui.toggle_value(&mut self.camera.ortho, "Ortho");
            ui.toggle_value(&mut self.wire, "Wireframe");
            if !build {
                ui.toggle_value(&mut self.dims, "Dimensions");
                ui.toggle_value(&mut self.explode, "Explode");
            }
        });
        let dt = ui.ctx().input(|i| i.stable_dt.min(0.1));
        if !build && a.kits > 0 {
            self.swing.controls(ui, dt);
        }
        if build {
            ui.horizontal(|ui| {
                if ui.button("Previous").clicked() {
                    self.step = self.step.saturating_sub(1);
                    self.progress = 0.;
                    self.playing = false
                }
                if ui
                    .button(if self.playing { "Pause" } else { "Play" })
                    .clicked()
                {
                    if self.step + 1 == a.parts.len() && self.progress >= 1. {
                        self.step = 0;
                        self.progress = 0.
                    }
                    self.playing = !self.playing
                }
                if ui.button("Next").clicked() {
                    self.step = (self.step + 1).min(a.parts.len() - 1);
                    self.progress = 0.;
                    self.playing = false
                }
                ui.strong(format!("{} / {}", self.step + 1, a.parts.len()));
            });
            if self.playing && self.progress > 2.5 {
                if self.step + 1 < a.parts.len() {
                    self.step += 1;
                    self.progress = 0.
                } else {
                    self.playing = false
                }
            }
            if self.playing || self.progress < 1. {
                self.progress += dt;
                ui.ctx().request_repaint()
            }
            self.selected = Some(a.graph.steps[self.step].part);
            ui.label(&a.manual.steps[self.step]);
            ui.small(a.manual.tools.join("  ·  "));
        } else {
            let goal = if self.explode { 1. } else { 0. };
            self.amount += (goal - self.amount).clamp(-dt * 2., dt * 2.);
            if self.amount != goal {
                ui.ctx().request_repaint()
            }
        }
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        if rect.width() < 2. || rect.height() < 2. {
            return;
        }
        if response.dragged() {
            let d = response.drag_delta();
            self.camera.yaw -= d.x * 0.009;
            self.camera.pitch = (self.camera.pitch + d.y * 0.009).clamp(-1.5, 1.5);
        }
        if response.hovered() {
            let scroll = ui.ctx().input(|i| i.smooth_scroll_delta.y);
            self.camera.zoom = (self.camera.zoom * (scroll * 0.002).exp()).clamp(0.4, 2.4)
        }
        let size =
            Vec3::from_array([self.p.width, self.p.height, self.p.depth].map(|d| d.0 as f32 / 1e6));
        let radius = size.length() * 0.5;
        let mut blocks = Vec::with_capacity(a.parts.len());
        for (index, s) in a.graph.steps.iter().enumerate() {
            if if build {
                index > self.step
            } else {
                self.hidden[s.part]
            } {
                continue;
            }
            let mut b = geometry::block(s.part, &a.parts[s.part]);
            b.center -= size * 0.5;
            let mut offset = Vec3::from_array(s.offset.map(|d| d as f32));
            if !build && b.upright {
                offset = Vec3::X * b.center.x / radius
            }
            let f = if build {
                if index == self.step {
                    (1. - self.progress).max(0.).powi(2)
                } else {
                    0.
                }
            } else {
                self.amount
            };
            b.center += offset * radius * 0.38 * f;
            b.ghost = !build && self.ghost[b.id];
            if let Some(hardware) = &s.fittings {
                let angle = if build {
                    0.
                } else {
                    self.swing.degrees.to_radians()
                };
                geometry::hang(&mut blocks, b, &a.parts[s.part], hardware, angle);
            } else {
                blocks.push(b);
            }
        }
        // Fit the entire swept volume once so the cabinet stays stationary during playback.
        let reach = if build {
            radius
        } else {
            a.parts
                .iter()
                .filter(|p| matches!(p.role, model::Role::Door { .. }))
                .map(|p| {
                    let z = size.z * 0.5 + p.size[0].0 as f32 / 1e6 + 0.006;
                    Vec3::new(size.x * 0.5, size.y * 0.5, z).length()
                })
                .fold(radius, f32::max)
        };
        let v = self.camera.view(
            reach * (1. + if build { 0.18 } else { self.amount * 0.32 }),
            rect.aspect_ratio(),
        );
        if response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let d = pos - rect.center();
            let (o, dir) = v.ray(V2::new(2. * d.x / rect.width(), -2. * d.y / rect.height()));
            self.selected = geometry::pick(&blocks, o, dir);
        }
        if let Some(state) = frame.wgpu_render_state() {
            renderer::draw(
                ui,
                rect,
                state.target_format,
                &v,
                Scene {
                    lines: &self.p.ornament.lines(),
                    blocks: &blocks,
                    selected: self.selected,
                    color: a.stock.color,
                    roughness: a.stock.roughness,
                    wire: self.wire,
                    floor: -size.y * 0.5 - 0.002,
                },
            );
        }
        if self.dims && !build && self.amount == 0. && self.swing.degrees == 0. {
            let painter = ui.painter().with_clip_rect(rect);
            let proj = |p| {
                let xy = v.project(p);
                rect.center() + vec2(xy.x * rect.width(), -xy.y * rect.height()) * 0.5
            };
            let start = Vec3::new(-size.x, -size.y, size.z) * 0.5;
            for (base, delta, num, shift) in [
                (start, Vec3::X * size.x, self.p.width, vec2(0., 24.)),
                (start, Vec3::Y * size.y, self.p.height, vec2(-24., 0.)),
                (
                    start + Vec3::X * size.x,
                    -Vec3::Z * size.z,
                    self.p.depth,
                    vec2(24., 12.),
                ),
            ] {
                let (l, r) = (proj(base), proj(base + delta));
                if l.distance(r) < 38. {
                    continue;
                }
                painter.line_segment([l + shift, r + shift], Stroke::new(1., TEAL));
                for c in [l, r] {
                    painter.line_segment([c, c + shift * 1.25], Stroke::new(1., TEAL));
                }
                let center = l + (r - l) * 0.5 + shift;
                painter.rect_filled(
                    Rect::from_center_size(center, vec2(73., 19.)),
                    3.,
                    Color32::WHITE,
                );
                painter.text(
                    center,
                    Align2::CENTER_CENTER,
                    num.to_string(),
                    FontId::monospace(11.),
                    INK,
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
            .exact_size(267.)
            .show(ui, |ui| {
                ScrollArea::vertical().show(ui, |ui| self.properties(ui))
            });
        egui::Panel::right("parts").exact_size(232.).show(ui, |ui| {
            ScrollArea::vertical().show(ui, |ui| self.parts(ui))
        });
        CentralPanel::default().show(ui, |ui| {
            if let Err(e) = &self.job {
                ui.heading("Check dimensions and stock");
                ui.colored_label(Color32::DARK_RED, e);
            } else if self.mode == Mode::Cutting {
                self.sheets(ui)
            } else {
                self.preview(ui, frame)
            }
        });
    }
}
