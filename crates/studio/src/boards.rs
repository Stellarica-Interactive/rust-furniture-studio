use super::*;
use manufacturing::materials::{Pattern, SAMPLES, Sample, Vendor, sample};
use model::Group as PartGroup;

#[derive(Default)]
pub(super) struct Picker {
    pub open: bool,
    group: PartGroup,
    vendor: Option<Vendor>,
    filter: Option<Pattern>,
}
fn swatch(ui: &mut Ui, s: &Sample, on: bool) -> Response {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 31.), Sense::click());
    let painter = ui.painter();
    if on || response.hovered() {
        painter.rect_filled(
            r,
            4.,
            if on {
                Color32::from_rgb(197, 232, 224)
            } else {
                Color32::from_gray(230)
            },
        );
    }
    let patch = Rect::from_min_size(r.min + vec2(4., 3.), vec2(46., 25.));
    let [r0, g, b] = s.rgb;
    painter.rect_filled(patch, 3., Color32::from_rgb(r0, g, b));
    let p = painter.with_clip_rect(patch);
    let line = Stroke::new(0.65, Color32::from_black_alpha(42));
    for i in 0..14 {
        let y = patch.top() + i as f32 * 2.;
        let x = patch.left() + i as f32 * 4.;
        match s.pattern {
            Pattern::Wood => {
                p.line_segment(
                    [
                        pos2(patch.left(), y),
                        pos2(patch.right(), y + (i as f32 * 1.6).sin() * 2.5),
                    ],
                    line,
                );
            }
            Pattern::Linen => {
                p.hline(patch.x_range(), y, line);
                p.vline(x, patch.y_range(), line);
            }
            Pattern::Stone => {
                p.line_segment([pos2(x - 10., y), pos2(x + 10., y - 14.)], line);
            }
            Pattern::Solid => break,
        }
    }
    painter.text(
        r.left_center() + vec2(56., 0.),
        Align2::LEFT_CENTER,
        s.name,
        FontId::proportional(12.),
        if on { TEAL } else { INK },
    );
    response
}
impl Picker {
    pub fn show(&mut self, ui: &mut Ui, p: &mut Project) {
        use PartGroup::*;
        heading(ui, "APPLY TO");
        ui.horizontal_wrapped(|ui| {
            for (group, name) in [
                (Case, "Case & default"),
                (Top, "Top"),
                (Base, "Base"),
                (Dividers, "Dividers"),
                (Shelves, "Shelves"),
                (Doors, "Doors"),
                (Back, "Back"),
            ] {
                if group == Shelves && p.cabinet.is_none() {
                    continue;
                }
                if ui.selectable_value(&mut self.group, group, name).changed() {
                    self.vendor = None;
                    self.filter = None;
                }
            }
        });
        let g = self.group;
        if g != Case {
            let mut custom = p.boards.contains_key(&g);
            if ui.checkbox(&mut custom, "Override case material").changed() {
                if custom {
                    p.boards.insert(g, p.board(Case));
                } else {
                    p.boards.remove(&g);
                }
                self.vendor = None;
            }
        }
        let initial = p.board(g);
        let mut b = initial;
        let current = sample(b.decor);
        ui.strong(current.map_or("Local plywood", |s| s.name));
        ui.small(format!(
            "{} mm   ·   {}",
            b.thickness,
            current.map_or("Local", |s| s.vendor().name())
        ));
        let vendor = self
            .vendor
            .get_or_insert(current.map_or(Vendor::Peca, Sample::vendor));
        ui.horizontal_wrapped(|ui| {
            for v in [Vendor::Peca, Vendor::Fabrica, Vendor::Local] {
                if ui.selectable_value(vendor, v, v.name()).clicked() {
                    self.filter = None;
                }
            }
        });
        if *vendor == Vendor::Local {
            if b.decor != Decor::Local && ui.button("Use local plywood").clicked() {
                b = Board {
                    decor: Decor::Local,
                    thickness: p.thickness,
                    edged: false,
                };
            }
            if b.decor == Decor::Local {
                Grid::new("local gauge").show(ui, |ui| {
                    dimension(ui, "Thickness", &mut b.thickness);
                });
                ui.horizontal(|ui| {
                    for f in [Finish::Oak, Finish::Walnut, Finish::Birch, Finish::Ivory] {
                        ui.selectable_value(&mut p.finish, f, format!("{f:?}"));
                    }
                });
                ui.small("Local veneer applies to all plywood panels.");
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.filter, None, "All");
                for (pattern, name) in [
                    (Pattern::Wood, "Wood"),
                    (Pattern::Solid, "Solid"),
                    (Pattern::Linen, "Linen"),
                    (Pattern::Stone, "Stone"),
                ] {
                    if SAMPLES
                        .iter()
                        .any(|s| s.vendor() == *vendor && s.pattern == pattern)
                    {
                        ui.selectable_value(&mut self.filter, Some(pattern), name);
                    }
                }
            });
            ScrollArea::vertical()
                .id_salt("swatches")
                .max_height(232.)
                .show(ui, |ui| {
                    for s in SAMPLES.iter().filter(|s| {
                        s.vendor() == *vendor && self.filter.is_none_or(|f| s.pattern == f)
                    }) {
                        if swatch(ui, s, s.decor == b.decor).clicked() {
                            b.decor = s.decor;
                            if !s.accepts(b.thickness, false) {
                                b.thickness = mm(19);
                            }
                            if !s.accepts(b.thickness, b.edged) {
                                b.edged = false;
                            }
                        }
                    }
                });
        }
        if let Some(s) = sample(b.decor) {
            heading(ui, "THICKNESS");
            ui.horizontal_wrapped(|ui| {
                for t in [8, 10, 16, 19, 30] {
                    if s.accepts(mm(t), false) {
                        ui.selectable_value(&mut b.thickness, mm(t), format!("{t} mm"));
                    }
                }
            });
            if s.accepts(b.thickness, true) {
                ui.checkbox(&mut b.edged, "Orla em 4 lados");
            } else {
                b.edged = false;
                ui.small("Sem orla");
            }
            if let Some(rate) = s.rate(b.thickness, b.edged) {
                ui.label(format!(
                    "€{}.{:02} / m²  ·  IVA included",
                    rate / 100,
                    rate % 100
                ));
            } else {
                ui.label("Supplier quote required");
            }
            ui.hyperlink_to("View supplier listing", s.vendor().url(b.thickness));
        }
        if b != initial {
            if g == Case && b.decor == Decor::Local {
                p.boards.remove(&Case);
                p.thickness = b.thickness;
            } else {
                p.boards.insert(g, b);
            }
        }
        ui.small("Approximate colours. Choosing a sample overrides the selected group.");
    }
}
