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
    pub selected: Option<usize>,
    pub color: [f32; 3],
    pub roughness: f32,
    pub wire: bool,
    pub floor: f32,
    pub lines: &'a [[i32; 4]],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Data {
    camera: [[f32; 4]; 6],
    panels: [[[f32; 4]; 3]; 48],
    lines: [[f32; 4]; 48],
}
struct Paint {
    format: TextureFormat,
    data: Data,
}
struct Resources {
    pipeline: RenderPipeline,
    buffer: Buffer,
    group: BindGroup,
}
pub fn draw(ui: &egui::Ui, rect: egui::Rect, format: TextureFormat, v: &View, s: Scene<'_>) {
    let mut data = Data {
        camera: [
            v.eye
                .extend(if v.ortho { v.distance } else { 0. })
                .to_array(),
            v.right.extend(s.blocks.len().min(48) as f32).to_array(),
            v.up.extend(s.wire as u8 as f32).to_array(),
            v.forward.extend(s.floor).to_array(),
            Vec3::from_array(s.color).extend(s.roughness).to_array(),
            [
                format.is_srgb() as u8 as f32,
                s.lines.len().min(48) as f32,
                0.,
                0.,
            ],
        ],
        panels: [[[0.; 4]; 3]; 48],
        lines: [[0.; 4]; 48],
    };
    for (row, line) in data.lines.iter_mut().zip(s.lines) {
        *row = line.map(|n| n as f32 / 1000.);
    }
    for (row, b) in data.panels.iter_mut().zip(s.blocks) {
        *row = [
            b.center.extend(b.upright as u8 as f32).to_array(),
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
                b.brass as u8 as f32,
            ],
        ]
    }
    ui.painter()
        .add(Callback::new_paint_callback(rect, Paint { format, data }));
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
            let group = d.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                }],
            });
            res.insert(Resources {
                pipeline,
                buffer,
                group,
            });
        }
        q.write_buffer(
            &res.get::<Resources>().unwrap().buffer,
            0,
            bytemuck::bytes_of(&self.data),
        );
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
