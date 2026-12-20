//! Analytic cuboids in metres, shared by viewport and picking.
pub use glam::{Vec2, Vec3};
use parry3d::{
    bounding_volume::Aabb,
    query::{Ray, RayCast},
};
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub id: usize,
    pub center: Vec3,
    pub half: Vec3,
    pub upright: bool,
    pub ghost: bool,
}
pub fn block(id: usize, b: &model::Panel) -> Block {
    let meters = |d: model::Um| d.0 as f32 / 1e6;
    let half = Vec3::from_array(b.size.map(meters)) * 0.5;
    Block {
        id,
        center: Vec3::from_array(b.origin.map(meters)) + half,
        half,
        upright: b.role == model::Role::Upright,
        ghost: false,
    }
}
pub fn pick(blocks: &[Block], origin: Vec3, dir: Vec3) -> Option<usize> {
    let ray = Ray::new(origin, dir);
    blocks
        .iter()
        .filter_map(|b| {
            Aabb::new(b.center - b.half, b.center + b.half)
                .cast_local_ray(&ray, 100., true)
                .map(|d| (d, b.id))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, i)| i)
}
#[test]
fn nearest() {
    let b = Block {
        id: 1,
        center: Vec3::ZERO,
        half: Vec3::ONE,
        upright: false,
        ghost: false,
    };
    assert_eq!(
        pick(
            &[
                b,
                Block {
                    id: 2,
                    center: Vec3::Z * 3.,
                    ..b
                }
            ],
            Vec3::Z * 6.,
            -Vec3::Z
        ),
        Some(2)
    )
}
