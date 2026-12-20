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
    pub angle: f32,
    pub door: bool,
    pub brass: bool,
}
pub fn block(id: usize, b: &model::Panel) -> Block {
    let meters = |d: model::Um| d.0 as f32 / 1e6;
    let half = Vec3::from_array(b.size.map(meters)) * 0.5;
    Block {
        id,
        center: Vec3::from_array(b.origin.map(meters)) + half,
        half,
        upright: b.role == model::Role::Upright,
        angle: 0.,
        door: matches!(b.role, model::Role::Door { .. }),
        brass: false,
        ghost: false,
    }
}
pub fn pick(blocks: &[Block], origin: Vec3, dir: Vec3) -> Option<usize> {
    blocks
        .iter()
        .filter_map(|b| {
            let inv = glam::Quat::from_rotation_y(-b.angle);
            let ray = Ray::new(inv * (origin - b.center), inv * dir);
            Aabb::new(-b.half, b.half)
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
        angle: 0.,
        door: false,
        brass: false,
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
impl Block {
    pub fn swing(&mut self, axis: Vec3, radians: f32) {
        self.angle = radians;
        self.center = axis + glam::Quat::from_rotation_y(radians) * (self.center - axis);
    }
    pub fn hardware(&self, center: Vec3, half: Vec3) -> Block {
        Block {
            center,
            half,
            door: false,
            brass: true,
            ..*self
        }
    }
}
pub fn hang(
    blocks: &mut Vec<Block>,
    mut b: Block,
    panel: &model::Panel,
    f: &joinery::Fittings,
    angle: f32,
) {
    let m = |v: model::Um| v.0 as f32 / 1e6;
    let sign = if f.hand == model::Hand::Left { 1. } else { -1. };
    let radians = -sign * angle;
    let corner = b.center + Vec3::new(-b.half.x, -b.half.y, b.half.z);
    let pivot = corner + Vec3::new(m(f.pivot_x - panel.origin[0]), 0., 0.002);
    for station in f.stations {
        let at = pivot + Vec3::Y * m(station);
        blocks.push(b.hardware(at - Vec3::X * sign * 0.006, Vec3::new(0.007, 0.015, 0.002)));
        let mut leaf = b.hardware(at + Vec3::X * sign * 0.009, Vec3::new(0.009, 0.015, 0.002));
        leaf.swing(pivot, radians);
        blocks.push(leaf);
    }
    let mut pull = b.hardware(
        corner + Vec3::new(m(f.pull[0]), m(f.pull[1]), 0.005),
        Vec3::new(0.008, 0.008, 0.005),
    );
    pull.swing(pivot, radians);
    b.swing(pivot, radians);
    blocks.extend([pull, b]);
}

#[test]
fn mirrored_hinge_motion_and_picking() {
    use model::*;
    for hand in [Hand::Left, Hand::Right] {
        let b = Panel {
            name: "Door".into(),
            role: Role::Door { bay: 0, hand },
            origin: [mm(0); 3],
            size: [mm(400), mm(300), mm(18)],
        };
        let f = joinery::fittings(&b).unwrap();
        let pivot = f.pivot_x.0 as f32 / 1e6;
        let mut solids = vec![];
        hang(
            &mut solids,
            block(7, &b),
            &b,
            &f,
            std::f32::consts::FRAC_PI_2,
        );
        let panel = solids.last().unwrap();
        assert!((panel.center.z - 0.2215).abs() < 1e-5);
        assert!(((panel.center.x - pivot).abs() - 0.011).abs() < 1e-5);
        assert_eq!(pick(&solids, Vec3::new(-1., 0.2, 0.3), Vec3::X), Some(7));
        assert_eq!(pick(&solids, Vec3::new(0.2, 0.2, 1.), -Vec3::Z), None);
    }
}

#[test]
fn shared_divider_pull_clearance() {
    use model::*;
    // Two mirrored leaves straddle a minimum-thickness (15 mm) divider.
    let mut solids = vec![];
    for (bay, hand, x) in [(0, Hand::Right, 0), (1, Hand::Left, 421)] {
        let p = Panel {
            name: "Door".into(),
            role: Role::Door { bay, hand },
            origin: [mm(x), mm(0), mm(0)],
            size: [mm(400), mm(300), mm(15)],
        };
        hang(
            &mut solids,
            block(bay, &p),
            &p,
            &joinery::fittings(&p).unwrap(),
            std::f32::consts::FRAC_PI_2,
        );
    }
    let a = solids[4];
    let b = solids[10];
    assert!(a.center.x + a.half.z < b.center.x - b.half.z);
}
