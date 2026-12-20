//! One persistent pipeline and uniform buffer per studio viewport.
use egui_wgpu::{Callback, CallbackResources, CallbackTrait, ScreenDescriptor, wgpu::*};
use geometry::{Block, Vec2, Vec3};
#[derive(Clone, Copy)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub ortho: bool,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw: 0.48,
            pitch: 0.32,
            zoom: 1.,
            ortho: false,
        }
    }
}
pub struct View {
    eye: Vec3,
    right: Vec3,
    up: Vec3,
    forward: Vec3,
    distance: f32,
    ortho: bool,
}
impl Camera {
    pub fn view(&self, radius: f32, aspect: f32) -> View {
        let (s, c) = self.yaw.sin_cos();
        let (v, u) = self.pitch.sin_cos();
        let forward = -Vec3::new(s * u, v, c * u);
        let right = Vec3::new(c, 0., -s);
        let distance = radius * 3.1 / aspect.min(1.) / self.zoom;
        View {
            eye: -forward * distance,
            right: right * aspect * 0.42,
            up: right.cross(forward) * 0.42,
            forward,
            distance,
            ortho: self.ortho,
        }
    }
}
impl View {
    /// Move an orthographic view to a detail while keeping the eye outside the case.
    pub fn focus(mut self, point: Vec3, standoff: f32) -> Self {
        self.eye = point - self.forward * standoff;
        self
    }
    pub fn ray(&self, uv: Vec2) -> (Vec3, Vec3) {
        let delta = self.right * uv.x + self.up * uv.y;
        if self.ortho {
            (self.eye + delta * self.distance, self.forward)
        } else {
            (self.eye, (self.forward + delta).normalize())
        }
    }
    pub fn project(&self, p: Vec3) -> Vec2 {
        let d = p - self.eye;
        let depth = if self.ortho {
            self.distance
        } else {
            d.dot(self.forward).max(0.001)
        };
        Vec2::new(
            d.dot(self.right) / self.right.length_squared(),
            d.dot(self.up) / self.up.length_squared(),
        ) / depth
    }
}
pub struct Scene<'a> {
    pub blocks: &'a [Block],
    pub heads: &'a [geometry::Head],
    pub selected: Option<usize>,
    pub finishes: &'a [[f32; 4]],
    pub stock_ids: &'a [usize],
    pub wire: bool,
    pub floor: f32,
    pub lines: &'a [[i32; 4]],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Data {
    camera: [[f32; 4]; 5],
    finishes: [[f32; 4]; 8],
    panels: [[[f32; 4]; 3]; 256],
    lines: [[f32; 4]; 48],
}
struct Paint {
    format: TextureFormat,
    data: Data,
    hardware: Vec<[f32; 4]>,
}
struct Resources {
    pipeline: RenderPipeline,
    buffer: Buffer,
    group: BindGroup,
    hardware: Buffer,
}
// Index the per-face heads by visible solid. A face miss takes one lookup,
// regardless of the total screw count. Heads never consume panel slots.
fn hardware_data(count: usize, heads: &[geometry::Head]) -> Vec<[f32; 4]> {
    let mut records = vec![[0.; 4]; count.max(1)];
    for h in heads {
        let row = &mut records[h.solid];
        row[1] += 1.;
        row[2] = h.normal.y;
        row[3] = h.normal.z;
    }
    let mut offset = records.len();
    for row in &mut records {
        let len = row[1] as usize;
        row[0] = offset as f32;
        row[1] = row[0];
        offset += len;
    }
    records.resize(offset, [0.; 4]);
    for h in heads {
        let index = records[h.solid][1] as usize;
        records[index] = h.centre.extend(h.radius).to_array();
        records[h.solid][1] += 1.;
    }
    records
}
fn hardware_buffer(
    d: &Device,
    pipeline: &RenderPipeline,
    uniform: &Buffer,
    size: u64,
) -> (Buffer, BindGroup) {
    let hardware = d.create_buffer(&BufferDescriptor {
        label: Some("Screw head positions"),
        size: size.next_power_of_two().max(4096),
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let group = d.create_bind_group(&BindGroupDescriptor {
        label: Some("Panel scene"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            BindGroupEntry {
                binding: 1,
                resource: hardware.as_entire_binding(),
            },
        ],
    });
    (hardware, group)
}
pub fn draw(ui: &egui::Ui, rect: egui::Rect, format: TextureFormat, v: &View, s: Scene<'_>) {
    let mut data = Data {
        camera: [
            v.eye
                .extend(if v.ortho { v.distance } else { 0. })
                .to_array(),
            v.right.extend(s.blocks.len().min(256) as f32).to_array(),
            v.up.extend(s.wire as u8 as f32).to_array(),
            v.forward.extend(s.floor).to_array(),
            [
                format.is_srgb() as u8 as f32,
                s.lines.len().min(48) as f32,
                0.84 / (rect.height() * ui.ctx().pixels_per_point()).max(1.),
                0.,
            ],
        ],
        finishes: [[0.; 4]; 8],
        panels: [[[0.; 4]; 3]; 256],
        lines: [[0.; 4]; 48],
    };
    data.finishes[..s.finishes.len()].copy_from_slice(s.finishes);
    for (row, line) in data.lines.iter_mut().zip(s.lines) {
        *row = line.map(|n| n as f32 / 1000.);
    }
    for (row, b) in data.panels.iter_mut().zip(s.blocks) {
        *row = [
            b.center
                .extend((s.stock_ids[b.id] + 1) as f32 * if b.upright { 1. } else { -1. })
                .to_array(),
            b.half
                .extend(if b.ghost {
                    -1.
                } else if s.selected == Some(b.id) {
                    1.
                } else {
                    0.
                })
                .to_array(),
            [
                b.angle.cos(),
                b.angle.sin(),
                b.door as u8 as f32,
                if let Some((metal, round)) = b.handle {
                    3. + metal.index() as f32 + if round { 3. } else { 0. }
                } else if b.pin_side != 0. {
                    2. * b.pin_side
                } else {
                    b.brass as u8 as f32
                },
            ],
        ]
    }
    ui.painter().add(Callback::new_paint_callback(
        rect,
        Paint {
            format,
            data,
            hardware: hardware_data(s.blocks.len(), s.heads),
        },
    ));
}
impl CallbackTrait for Paint {
    fn prepare(
        &self,
        d: &Device,
        q: &Queue,
        _: &ScreenDescriptor,
        _: &mut CommandEncoder,
        res: &mut CallbackResources,
    ) -> Vec<CommandBuffer> {
        let packed = bytemuck::cast_slice(&self.hardware);
        if res.get::<Resources>().is_none() {
            let module = d.create_shader_module(include_wgsl!("wood.wgsl"));
            let pipeline = d.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("Panel preview"),
                layout: None,
                vertex: VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    targets: &[Some(self.format.into())],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
            let buffer = d.create_buffer(&BufferDescriptor {
                label: None,
                size: std::mem::size_of::<Data>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let (hardware, group) = hardware_buffer(d, &pipeline, &buffer, packed.len() as u64);
            res.insert(Resources {
                hardware,
                pipeline,
                buffer,
                group,
            });
        }
        let r = res.get_mut::<Resources>().unwrap();
        if r.hardware.size() < packed.len() as u64 {
            (r.hardware, r.group) = hardware_buffer(d, &r.pipeline, &r.buffer, packed.len() as u64);
        }
        q.write_buffer(&r.buffer, 0, bytemuck::bytes_of(&self.data));
        q.write_buffer(&r.hardware, 0, packed);
        vec![]
    }
    fn paint(
        &self,
        _: egui::epaint::PaintCallbackInfo,
        pass: &mut RenderPass<'static>,
        res: &CallbackResources,
    ) {
        if let Some(r) = res.get::<Resources>() {
            pass.set_pipeline(&r.pipeline);
            pass.set_bind_group(0, &r.group, &[]);
            pass.draw(0..3, 0..1)
        }
    }
}
#[test]
fn projection() {
    for ortho in [true, false] {
        let v = Camera {
            ortho,
            ..Default::default()
        }
        .view(1., 1.4);
        let uv = Vec2::new(0.4, -0.5);
        let (o, d) = v.ray(uv);
        assert!(v.project(o + d * 2.).distance(uv) < 1e-5)
    }
}
#[test]
fn hardware_ranges_are_contiguous_even_for_interleaved_parts() {
    let head = |solid, x| geometry::Head {
        solid,
        centre: Vec3::new(x, 0., 0.),
        normal: Vec3::Y,
        radius: 0.004,
        drill: None,
    };
    let packed = hardware_data(3, &[head(2, 1.), head(0, 2.), head(2, 3.)]);
    assert_eq!(packed[0], [3., 4., 1., 0.]);
    assert_eq!(packed[1], [4., 4., 0., 0.]);
    assert_eq!(packed[2], [4., 6., 1., 0.]);
    assert_eq!([packed[3][0], packed[4][0], packed[5][0]], [2., 1., 3.]);
    assert_eq!(hardware_data(0, &[]).len(), 1);
}
