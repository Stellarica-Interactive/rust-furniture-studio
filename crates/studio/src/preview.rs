use super::*;
use geometry::{Block, Head};
use std::f32::consts::FRAC_PI_2;

#[derive(Default)]
pub(super) struct Inspection {
    active: bool,
    handles: bool,
    index: usize,
    last_opening: Option<usize>,
    orbit: V2,
    zoom: f32,
}
impl Inspection {
    fn reset(&mut self) {
        self.zoom = 1.;
        self.orbit = if self.handles {
            V2::new(0.47, 0.18)
        } else {
            V2::ZERO
        };
    }
    fn controls(&mut self, ui: &mut Ui, a: &Plan, blocks: &[Block], heads: &[Head]) {
        if heads.is_empty() {
            ui.label(if self.handles {
                "No handles installed on visible parts."
            } else {
                "No screws installed on visible parts."
            });
            return;
        }
        let count = heads.len();
        self.index = self.index.min(count - 1);
        ui.horizontal_wrapped(|ui| {
            let old = self.index;
            if ui
                .button(if self.handles {
                    "Previous handle"
                } else {
                    "Previous screw"
                })
                .clicked()
            {
                self.index = (self.index + count - 1) % count;
            }
            if ui
                .button(if self.handles {
                    "Next handle"
                } else {
                    "Next screw"
                })
                .clicked()
            {
                self.index = (self.index + 1) % count;
            }
            let name = |i: usize| &a.parts[blocks[heads[i].solid].id].name;
            ComboBox::from_id_salt("inspect hardware")
                .selected_text(name(self.index))
                .show_ui(ui, |ui| {
                    let mut last = None;
                    for (i, h) in heads.iter().enumerate() {
                        let part = blocks[h.solid].id;
                        if last != Some(part)
                            && ui
                                .selectable_label(
                                    part == blocks[heads[self.index].solid].id,
                                    name(i),
                                )
                                .clicked()
                        {
                            self.index = i;
                        }
                        last = Some(part);
                    }
                });
            if old != self.index {
                self.reset();
            }
            let head = &heads[self.index];
            if self.handles {
                if let Some(f) = a
                    .graph
                    .steps
                    .iter()
                    .find(|s| s.part == blocks[head.solid].id)
                    .and_then(|s| s.fittings.as_ref())
                {
                    ui.label(f.pull.handle.description());
                }
            } else if let Some([x, offset]) = head.drill {
                let face = if head.normal.y < 0. {
                    "Underside"
                } else if head.normal.y > 0. {
                    "Top"
                } else {
                    "Rear"
                };
                let edge = if head.normal.y == 0. {
                    "panel bottom"
                } else {
                    "front"
                };
                ui.label(format!("{face} · 4 × 45 mm"))
                    .on_hover_text(format!(
                        "X {x} mm from cabinet left, {offset} mm from {edge}"
                    ));
            } else if blocks[head.solid].brass {
                ui.label("Hinge · illustrative");
            } else {
                ui.label("Pull · illustrative");
            }
            ui.small(format!("{} / {}", self.index + 1, count));
            if ui.button("Done").clicked() {
                self.active = false;
            }
        });
    }
    fn view(
        &mut self,
        ui: &Ui,
        response: &Response,
        h: &Head,
        blocks: &[Block],
        aspect: f32,
    ) -> renderer::View {
        if response.dragged() {
            let d = response.drag_delta();
            self.orbit =
                (self.orbit + V2::new(-d.x, d.y) * 0.008).clamp(V2::splat(-1.1), V2::splat(1.1));
        }
        if response.hovered() {
            let scroll = ui.ctx().input(|i| i.smooth_scroll_delta.y);
            self.zoom = (self.zoom * (scroll * 0.003).exp()).clamp(0.06, 5.);
        }
        let (centre, n) = h.world(blocks);
        let (yaw, pitch) = if n.y.abs() > 0.99 {
            (
                self.orbit.x,
                n.y.signum() * (FRAC_PI_2 - 0.18) + self.orbit.y,
            )
        } else {
            (n.x.atan2(n.z) + self.orbit.x, 0.12 + self.orbit.y)
        };
        // A short orthographic standoff lets us inspect inside faces through the
        // cabinet opening, even when the pull screw faces the back panel.
        Camera {
            yaw,
            pitch,
            ortho: true,
            zoom: self.zoom,
        }
        .view(if self.handles { h.radius } else { 0.026 }, aspect)
        .focus(centre, if self.handles { 0.12 } else { 0.035 })
    }
}
impl Studio {
    pub(super) fn preview(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        let Ok(a) = &self.job else { return };
        let build = self.mode == Mode::Build;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Fit").clicked() {
                self.inspection.active = false;
                self.camera = Camera::default()
            }
            if ui.button("Front").clicked() {
                self.inspection.active = false;
                self.camera = Camera {
                    yaw: 0.,
                    pitch: 0.,
                    zoom: 1.,
                    ortho: true,
                }
            }
            ui.toggle_value(&mut self.camera.ortho, "Ortho");
            ui.toggle_value(&mut self.wire, "Wireframe");
            if a.kits == 0 && self.inspection.handles {
                self.inspection.active = false;
            }
            for (handles, label) in [(false, "Inspect screws"), (true, "Inspect handles")] {
                if handles && a.kits == 0 {
                    continue;
                }
                let on = self.inspection.active && self.inspection.handles == handles;
                if ui.selectable_label(on, label).clicked() {
                    self.inspection.active = !on;
                    self.inspection.handles = handles;
                    self.inspection.index = 0;
                    self.inspection.reset();
                    self.inspection.last_opening = None;
                }
            }
            if !build {
                ui.toggle_value(&mut self.dims, "Dimensions");
                ui.toggle_value(&mut self.explode, "Explode");
            }
        });
        let dt = ui.ctx().input(|i| i.stable_dt.min(0.1));
        if !build && a.kits > 0 {
            self.swing.controls(ui, dt, a.swing_limit);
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
        let size =
            Vec3::from_array([self.p.width, self.p.height, self.p.depth].map(|d| d.0 as f32 / 1e6));
        let radius = size.length() * 0.5;
        let mut blocks = Vec::with_capacity(a.parts.len());
        let mut heads = Vec::with_capacity(a.screws + 4 * a.hinges + 2 * a.kits);
        let mut handles = vec![];
        let mut panels = [None; MAX_PARTS];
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
            if !build && a.parts[s.part].role == model::Role::Divider {
                offset = Vec3::new(0.5 * b.center.x / radius, 0., 0.35)
            } else if !build && a.parts[s.part].role == model::Role::Shelf {
                offset = Vec3::new(0., 0.25 * b.center.y / radius, 0.65)
            } else if !build && a.parts[s.part].role == model::Role::Upright {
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
                let first = blocks.len();
                geometry::hang(&mut blocks, b, &a.parts[s.part], hardware, angle);
                geometry::kit_heads(&mut heads, &blocks, first, hardware);
                if self.inspection.active && self.inspection.handles {
                    // Track the door so the inspection camera follows its swing.
                    let solid = blocks.len() - 1;
                    let half = blocks[solid].half;
                    let pull = &hardware.pull;
                    let [x, y] = pull.centre.map(|u| u.0 as f32 / 1e6);
                    let span = pull
                        .pieces
                        .iter()
                        .flat_map(|p| p.size)
                        .max()
                        .unwrap_or_default();
                    handles.push(Head {
                        solid,
                        centre: Vec3::new(x - half.x, y - half.y, half.z + 0.013),
                        normal: Vec3::Z,
                        radius: (span.0 as f32 / 1e6 * 0.68).max(0.028),
                        drill: None,
                    });
                }
            } else {
                panels[s.part] = Some(blocks.len());
                blocks.push(b);
            }
        }
        // Underside screws belong to the upright installation step but sit on
        // the base. Show each joint only after its parts have come together.
        let mut case_heads = Vec::with_capacity(a.screws);
        for (index, s) in a.graph.steps.iter().enumerate() {
            if build && (index > self.step || (index == self.step && self.progress < 1.)) {
                break;
            }
            for j in &s.joints {
                if let Some(solid) = panels[j.through] {
                    geometry::case_heads(&mut case_heads, solid, &a.parts[j.through], j);
                }
            }
        }
        case_heads.append(&mut heads);
        let heads = case_heads;
        if self.inspection.active
            && self.inspection.handles
            && !build
            && self.p.cabinet.is_some()
            && self.inspection.last_opening != Some(self.editor.selected)
        {
            self.inspection.last_opening = Some(self.editor.selected);
            if let Some(i) = handles.iter().position(|h| {
                matches!(a.parts[blocks[h.solid].id].role,
                model::Role::Front { opening, .. } if opening==self.editor.selected)
            }) {
                self.inspection.index = i;
            }
        }
        let targets = if self.inspection.handles {
            &handles
        } else {
            &heads
        };
        if self.inspection.active {
            self.inspection.controls(ui, a, &blocks, targets);
        }
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        if rect.width() < 2. || rect.height() < 2. {
            return;
        }
        if !self.inspection.active && response.dragged() {
            let d = response.drag_delta();
            self.camera.yaw -= d.x * 0.009;
            self.camera.pitch = (self.camera.pitch + d.y * 0.009).clamp(-1.5, 1.5);
        }
        if !self.inspection.active && response.hovered() {
            let scroll = ui.ctx().input(|i| i.smooth_scroll_delta.y);
            self.camera.zoom = (self.camera.zoom * (scroll * 0.002).exp()).clamp(0.4, 2.4)
        }

        // Fit the entire swept volume once so the cabinet stays stationary during playback.
        let reach = if build {
            radius
        } else {
            a.parts
                .iter()
                .filter(|p| p.role.door())
                .map(|p| {
                    let z = size.z * 0.5 + p.size[0].0 as f32 / 1e6 + 0.006;
                    Vec3::new(size.x * 0.5, size.y * 0.5, z).length()
                })
                .fold(radius, f32::max)
        };
        let mut v = self.camera.view(
            reach * (1. + if build { 0.18 } else { self.amount * 0.32 }),
            rect.aspect_ratio(),
        );
        if self.inspection.active
            && let Some(head) = targets.get(self.inspection.index)
        {
            v = self
                .inspection
                .view(ui, &response, head, &blocks, rect.aspect_ratio());
        }
        if response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let d = pos - rect.center();
            let (o, dir) = v.ray(V2::new(2. * d.x / rect.width(), -2. * d.y / rect.height()));
            self.selected = geometry::pick(&blocks, o, dir);
        }
        if let Some(state) = frame.wgpu_render_state() {
            let finishes: Vec<_> = a
                .quote
                .items
                .iter()
                .map(|item| {
                    let s = &item.stock;
                    let [r, g, b] = s.color;
                    [r, g, b, s.pattern as u8 as f32 + s.roughness]
                })
                .collect();
            renderer::draw(
                ui,
                rect,
                state.target_format,
                &v,
                Scene {
                    lines: &self.p.ornament.lines(),
                    blocks: &blocks,
                    heads: &heads,
                    selected: self.selected,
                    finishes: &finishes,
                    stock_ids: &a.stock_ids,
                    wire: self.wire,
                    floor: -size.y * 0.5 - 0.002,
                },
            );
        }
        if !self.inspection.active
            && self.dims
            && !build
            && self.amount == 0.
            && self.swing.degrees == 0.
        {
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
