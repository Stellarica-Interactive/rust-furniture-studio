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
    /// Horizontal direction from the fixed hinge leaf to its pin, zero for other solids.
    pub pin_side: f32,
    pub handle: Option<(model::Metal, bool)>,
}
pub fn block(id: usize, b: &model::Panel) -> Block {
    let meters = |d: model::Um| d.0 as f32 / 1e6;
    let half = Vec3::from_array(b.size.map(meters)) * 0.5;
    Block {
        id,
        center: Vec3::from_array(b.origin.map(meters)) + half,
        half,
        upright: matches!(
            b.role,
            model::Role::Upright | model::Role::Divider | model::Role::Front { .. }
        ),
        angle: 0.,
        door: b.role.door(),
        brass: false,
        pin_side: 0.,
        handle: None,
        ghost: false,
    }
}
/// Face-local detail on a single rendered solid. A hinge leaf and its door share
/// a selection ID but use different solid indices and transforms.
#[derive(Clone, Copy, Debug)]
pub struct Head {
    pub solid: usize,
    pub centre: Vec3,
    pub normal: Vec3,
    pub radius: f32,
    /// Unrounded drilling references for case screws only.
    pub drill: Option<[model::Um; 2]>,
}
impl Head {
    pub fn world(&self, blocks: &[Block]) -> (Vec3, Vec3) {
        let b = blocks[self.solid];
        let rot = glam::Quat::from_rotation_y(b.angle);
        (b.center + rot * self.centre, rot * self.normal)
    }
}
fn metres(v: model::Um) -> f32 {
    v.0 as f32 / 1e6
}

pub fn case_heads(out: &mut Vec<Head>, solid: usize, panel: &model::Panel, joint: &joinery::Joint) {
    let half = Vec3::from_array(panel.size.map(metres)) * 0.5;
    let normal = Vec3::from_array(joint.face.normal().map(f32::from));
    out.extend(
        joint
            .head_centres(panel)
            .zip(&joint.holes)
            .map(|(pos, &hole)| Head {
                solid,
                centre: Vec3::from_array(pos.map(metres)) - half,
                normal,
                radius: metres(joinery::HEAD_RADIUS),
                drill: Some(hole),
            }),
    );
}

/// The hardware kit has no drilling template. Two illustrative fixings on
/// each leaf and the pull bolts on the inside travel with their own surfaces.
pub fn kit_heads(out: &mut Vec<Head>, blocks: &[Block], first: usize, f: &joinery::Fittings) {
    for (i, b) in blocks
        .iter()
        .enumerate()
        .skip(first)
        .take(2 * f.stations.len())
    {
        for offset in joinery::PLATE_OFFSETS {
            out.push(Head {
                solid: i,
                centre: Vec3::new(0., metres(offset), b.half.z),
                normal: Vec3::Z,
                radius: metres(joinery::PLATE_RADIUS),
                drill: None,
            });
        }
    }
    let solid = first + 2 * f.stations.len() + f.pull.pieces.len();
    let half = blocks[solid].half;
    for &[x, y] in &f.pull.holes {
        out.push(Head {
            solid,
            centre: Vec3::new(metres(x), metres(y), 0.) - half,
            normal: -Vec3::Z,
            radius: metres(joinery::HEAD_RADIUS),
            drill: None,
        });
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
        pin_side: 0.,
        handle: None,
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
    for &station in &f.stations {
        let at = pivot + Vec3::Y * m(station);
        let mut fixed = b.hardware(at - Vec3::X * sign * 0.006, Vec3::new(0.007, 0.015, 0.002));
        fixed.pin_side = sign;
        blocks.push(fixed);
        let mut leaf = b.hardware(at + Vec3::X * sign * 0.009, Vec3::new(0.009, 0.015, 0.002));
        leaf.swing(pivot, radians);
        blocks.push(leaf);
    }
    for piece in &f.pull.pieces {
        let mut pull = b.hardware(
            corner + Vec3::from_array(piece.centre.map(m)),
            Vec3::from_array(piece.size.map(m)) * 0.5,
        );
        pull.handle = Some((f.pull.handle.finish, piece.round));
        pull.swing(pivot, radians);
        blocks.push(pull);
    }
    b.swing(pivot, radians);
    blocks.push(b);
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
#[test]
fn screws_follow_the_moving_leaf_and_pull_only() {
    use model::*;
    for hand in [Hand::Left, Hand::Right] {
        let p = Panel {
            name: "Door".into(),
            role: Role::Door { bay: 0, hand },
            origin: [mm(0); 3],
            size: [mm(400), mm(700), mm(18)],
        };
        let fittings = joinery::fittings(&p).unwrap();
        let positions = |angle| {
            let mut blocks = Vec::new();
            hang(&mut blocks, block(0, &p), &p, &fittings, angle);
            let mut heads = Vec::new();
            kit_heads(&mut heads, &blocks, 0, &fittings);
            assert!(heads.iter().all(|h| h.drill.is_none()));
            heads.iter().map(|h| h.world(&blocks)).collect::<Vec<_>>()
        };
        let closed = positions(0.);
        let open = positions(std::f32::consts::FRAC_PI_2);
        assert_eq!(open.len(), 9);
        assert_eq!(open[0], closed[0]);
        assert!(open[2].0.distance(closed[2].0) > 0.01);
        assert!(open[8].0.distance(closed[8].0) > 0.45);
        assert_eq!(closed[8].1, -Vec3::Z);
        assert!(open[2].1.dot(open[8].1) < -0.999);
    }
}
