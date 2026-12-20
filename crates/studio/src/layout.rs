use super::*;
pub struct Editor {
    pub(super) selected: usize,
    corner: Option<usize>,
    merging: bool,
    split: u32,
    history: Vec<(Cabinet, usize)>,
    message: String,
    pub large: bool,
}
impl Default for Editor {
    fn default() -> Self {
        Self {
            selected: 0,
            corner: None,
            merging: false,
            split: 50,
            history: vec![],
            message: String::new(),
            large: false,
        }
    }
}
impl Editor {
    fn reset_selection(&mut self, id: usize) {
        self.selected = id;
        self.corner = None;
        self.merging = false;
        self.message.clear();
    }
    pub fn elevation(&mut self, ui: &mut Ui, p: &Project, large: bool) {
        let Some(layout) = &p.cabinet else { return };
        let size = ui.available_size();
        let ratio = (p.width.0 as f32 / p.height.0.max(1) as f32).clamp(0.35, 3.0);
        let width = size
            .x
            .min(if large { size.y * ratio } else { 210. * ratio });
        let (box_rect, _) = ui.allocate_exact_size(vec2(size.x, width / ratio), Sense::hover());
        let frame = Rect::from_center_size(box_rect.center(), vec2(width, width / ratio));
        let pos = |a: [u32; 2]| {
            frame.left_bottom()
                + vec2(a[0] as f32 * frame.width(), -(a[1] as f32) * frame.height()) / GRID as f32
        };
        ui.painter().rect_filled(frame, 3., INK);
        let selected = layout.cells[self.selected];
        let group = self.corner.map(|id| selected.bounds(layout.cells[id]));
        for (i, c) in layout.cells.iter().enumerate() {
            let r = Rect::from_two_pos(pos(c.min), pos(c.max)).shrink(if large { 2. } else { 1. });
            if !r.is_positive() {
                continue;
            }
            let [w, h] = c.clear([p.width, p.height], p.thickness);
            let response = ui
                .interact(r, ui.scope_id().with(("opening", large, i)), Sense::click())
                .on_hover_text(format!("Opening {}   ·   {w} × {h} mm", i + 1));
            if response.clicked() {
                if (self.merging || ui.ctx().input(|i| i.modifiers.shift)) && i != self.selected {
                    self.corner = Some(i);
                    self.merging = true;
                    self.message.clear();
                } else {
                    self.reset_selection(i)
                }
            }
            let active = self.selected == i || group.is_some_and(|g| c.inside(g));
            let fill = if active {
                TEAL
            } else if response.hovered() {
                Color32::from_rgb(170, 220, 210)
            } else if c.front == Front::Open {
                Color32::from_rgb(230, 238, 237)
            } else {
                Color32::from_rgb(233, 210, 171)
            };
            let ink = if active { Color32::WHITE } else { INK };
            let painter = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
            painter.rect_filled(r, 1., fill);
            if c.front == Front::Pair {
                painter.line_segment([r.center_top(), r.center_bottom()], Stroke::new(1., ink));
            }
            if c.front != Front::Open {
                for side in [-1, 1] {
                    let x = match c.front {
                        Front::Left if side == 1 => r.right() - 6.,
                        Front::Right if side == 1 => r.left() + 6.,
                        Front::Pair => r.center().x + side as f32 * 5.,
                        _ => continue,
                    };
                    painter.circle_filled(pos2(x, r.center().y), if large { 3. } else { 1.8 }, ink);
                }
            }
            for level in c.shelf_lines() {
                let y = pos([0, level]).y;
                painter.hline(r.x_range(), y, Stroke::new(1., ink.gamma_multiply(0.32)));
            }
            let label = if large && r.width() > 105. && r.height() > 52. {
                format!(
                    "{}   ·   {:?}\n{:.1} × {:.1}",
                    i + 1,
                    c.front,
                    w.0 as f64 / 1000.,
                    h.0 as f64 / 1000.
                )
            } else {
                (i + 1).to_string()
            };
            painter.text(
                if c.front != Front::Open {
                    r.left_top() + vec2(4., 3.)
                } else {
                    r.center()
                },
                if c.front != Front::Open {
                    Align2::LEFT_TOP
                } else {
                    Align2::CENTER_CENTER
                },
                label,
                FontId::proportional(if large { 13. } else { 11. }),
                ink,
            );
        }
    }
    pub fn controls(&mut self, ui: &mut Ui, p: &mut Project) {
        heading(ui, "COMPARTMENTS");
        self.elevation(ui, p, false);
        let Some(layout) = &mut p.cabinet else { return };
        let before = (layout.clone(), self.selected);
        let mut undo = false;
        ui.horizontal(|ui| {
            ui.toggle_value(&mut self.large, "Enlarge");
            if ui.toggle_value(&mut self.merging, "Merge…").changed() {
                self.corner = None;
                self.message.clear();
            }
            undo = ui
                .add_enabled(!self.history.is_empty(), Button::new("Undo"))
                .clicked();
        });
        if undo && let Some((prev, id)) = self.history.pop() {
            *layout = prev;
            self.reset_selection(id);
            return;
        }
        let cell = layout.cells[self.selected];
        let size = [p.width, p.height];
        let [w, h] = cell.clear(size, p.thickness);
        if self.merging {
            if let Some(last) = self.corner {
                ui.label("Merge highlighted openings and remove their shelves and doors.");
                if ui.button("Merge selection").clicked() {
                    match layout.merge(self.selected, last) {
                        Ok(id) => self.reset_selection(id),
                        Err(e) => self.message = e,
                    }
                }
                if cell.min[0] == layout.cells.get(last).map_or(GRID, |v| v.min[0])
                    && self.corner.is_some()
                {
                    ui.label("Or keep a vertical stack of shelves behind one front");
                    ui.horizontal(|ui| {
                        for front in [Front::Left, Front::Right, Front::Pair] {
                            if ui.button(format!("{front:?}")).clicked() {
                                match layout.enclose(self.selected, last, front) {
                                    Ok(id) => self.reset_selection(id),
                                    Err(e) => self.message = e,
                                }
                            }
                        }
                    });
                }
            } else {
                ui.label("Click the opposite corner of the area to merge.");
            }
        } else {
            ui.strong(format!(
                "Opening {}   ·   {:.1} × {:.1} mm",
                self.selected + 1,
                w.0 as f64 / 1000.,
                h.0 as f64 / 1000.
            ));
            let edit = &mut layout.cells[self.selected];
            ui.horizontal(|ui| {
                for f in [Front::Open, Front::Left, Front::Right, Front::Pair] {
                    ui.selectable_value(&mut edit.front, f, format!("{f:?}"));
                }
            });
            if edit.front != Front::Open {
                let mut custom = edit.handle.is_some();
                if ui
                    .checkbox(&mut custom, "Custom handle for this opening")
                    .changed()
                {
                    edit.handle = custom.then_some(p.handle);
                }
                if let Some(handle) = &mut edit.handle {
                    ui.push_id(("opening handle", self.selected), |ui| {
                        handle_controls(ui, handle)
                    });
                }
            }
            ui.horizontal(|ui| {
                ui.label("Inside shelves");
                if ui.add(Slider::new(&mut edit.shelves, 0..=8)).changed() {
                    edit.levels = None;
                }
            });
            ui.horizontal(|ui| {
                ui.label("Split at");
                ui.add(Slider::new(&mut self.split, 10..=90).suffix("%"));
            });
            ui.horizontal(|ui| {
                for (axis, name) in [(0, "Add divider"), (1, "Add shelf")] {
                    if ui
                        .button(name)
                        .on_hover_text(
                            "Replace this opening with two empty ones, split from left or bottom",
                        )
                        .clicked()
                    {
                        match layout.split(self.selected, axis, self.split) {
                            Ok(()) => self.message.clear(),
                            Err(e) => self.message = e,
                        }
                    }
                }
            });
            if cell.shelves > 0 {
                ui.collapsing("Edit inside shelf heights", |ui| {
                    let mut levels = [0; 8];
                    for (i, y) in cell.shelf_lines().enumerate() {
                        levels[i] = y;
                    }
                    let pitch = (size[1] - p.thickness).0;
                    if pitch <= 0 {
                        return;
                    }
                    for (i, y) in levels.iter_mut().take(cell.shelves as usize).enumerate() {
                        let mut value = plane(*y, size[1], p.thickness).0 as f64 / 1000.;
                        ui.horizontal(|ui| {
                            ui.label(format!("Shelf {}", i + 1));
                            if ui
                                .add(DragValue::new(&mut value).speed(1.).suffix(" mm"))
                                .changed()
                            {
                                *y = (value * 1000. * GRID as f64 / pitch as f64).round() as u32;
                            }
                        });
                    }
                    let old_levels = layout.cells[self.selected].levels;
                    if !cell
                        .shelf_lines()
                        .eq(levels.iter().copied().take(cell.shelves as usize))
                    {
                        layout.cells[self.selected].levels = Some(levels);
                        if let Err(e) = layout.validate() {
                            layout.cells[self.selected].levels = old_levels;
                            self.message = e
                        } else {
                            self.message.clear()
                        }
                    }
                    ui.small("Shelf undersides from case bottom.");
                    if ui.button("Space evenly").clicked() {
                        layout.cells[self.selected].levels = None;
                    }
                });
            }
            ui.collapsing("Resize shared boundaries", |ui| {
                for axis in 0..2 {
                    let pitch = (size[axis] - p.thickness).0;
                    if pitch <= 0 {
                        continue;
                    }
                    for (side, edge) in [cell.min[axis], cell.max[axis]].into_iter().enumerate() {
                        if edge == 0 || edge == GRID {
                            continue;
                        }
                        let mut mm = plane(edge, size[axis], p.thickness).0 as f64 / 1000.;
                        ui.horizontal(|ui| {
                            ui.label([["Left", "Right"], ["Bottom", "Top"]][axis][side]);
                            if ui
                                .add(DragValue::new(&mut mm).speed(1.).suffix(" mm"))
                                .changed()
                            {
                                let to = (mm * 1000. * GRID as f64 / pitch as f64).round() as u32;
                                match layout.resize(axis, edge, to) {
                                    Ok(()) => self.message.clear(),
                                    Err(e) => self.message = e,
                                }
                            }
                        });
                    }
                }
                ui.small("Positions from case left or bottom. Aligned edges move together.");
            });
        }
        if before.0 != *layout {
            if self.history.len() >= 64 {
                self.history.remove(0);
            }
            self.history.push(before);
        }
        if !self.message.is_empty() {
            ui.colored_label(Color32::DARK_RED, &self.message);
        }
    }
}
