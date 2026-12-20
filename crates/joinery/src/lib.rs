use model::*;
mod handles;
pub use handles::{Pull, PullPart};
#[derive(Debug, Clone, Copy)]
pub enum Face {
    Underside,
    Upper,
    Rear,
}
#[derive(Debug, Clone)]
pub struct Joint {
    pub through: usize,
    pub into: usize,
    pub face: Face,
    /// X from cabinet left and distance from front (rear face: height from base).
    pub holes: Vec<[Um; 2]>,
}
/// Outward face normals in cabinet axes (+Y up, +Z toward the viewer).
impl Face {
    pub fn normal(self) -> [i8; 3] {
        match self {
            Self::Underside => [0, -1, 0],
            Self::Upper => [0, 1, 0],
            Self::Rear => [0, 0, -1],
        }
    }
}
impl Joint {
    /// Flush head centres relative to the drilled board's lower left rear corner.
    /// The drilling schedule references cabinet X, and each back strip's own bottom.
    pub fn head_centres(&self, board: &Panel) -> impl Iterator<Item = [Um; 3]> + '_ {
        let [_, h, d] = board.size;
        let left = board.origin[0];
        self.holes.iter().map(move |&[x, offset]| match self.face {
            Face::Rear => [x - left, offset, mm(0)],
            Face::Upper => [x - left, h, d - offset],
            Face::Underside => [x - left, mm(0), d - offset],
        })
    }
}

/// Display dimensions only. Pilot and countersink dimensions depend on the actual hardware.
pub const HEAD_RADIUS: Um = mm(4);
pub const PLATE_RADIUS: Um = Um(2650);
pub const PLATE_OFFSETS: [Um; 2] = [mm(-8), mm(8)];
pub const FASTENER: &str = "4 x 45 mm countersunk wood screw";
pub fn joints(p: &Project, parts: &[Panel]) -> Vec<Joint> {
    let mut out = vec![];
    if p.cabinet.is_some() {
        for i in [1, 2] {
            let x = parts[i].origin[0] + Um(p.thickness.0 / 2);
            for (through, face) in [(0, Face::Underside), (3, Face::Upper)] {
                out.push(Joint {
                    through,
                    into: i,
                    face,
                    holes: spaced(x, mm(40), p.depth - p.thickness - mm(40)),
                });
            }
        }
        for (through, b) in parts
            .iter()
            .enumerate()
            .filter(|(_, b)| b.role == Role::Back)
        {
            for (into, u) in parts
                .iter()
                .enumerate()
                .filter(|(_, u)| matches!(u.role, Role::Upright | Role::Divider))
            {
                let start = (u.origin[1] - b.origin[1]).max(mm(0)) + mm(40);
                let end = (u.origin[1] + u.size[1] - b.origin[1]).min(b.size[1]) - mm(40);
                if end > start {
                    out.push(Joint {
                        through,
                        into,
                        face: Face::Rear,
                        holes: spaced(u.origin[0] + Um(p.thickness.0 / 2), start, end),
                    });
                }
            }
        }
        return out;
    }
    for (i, u) in parts
        .iter()
        .enumerate()
        .filter(|(_, v)| v.role == Role::Upright)
    {
        let x = u.origin[0] + Um(p.thickness.0 / 2);
        for (through, face) in [
            (0, Face::Underside),
            (p.bays as usize + 2, Face::Upper),
            (p.bays as usize + 3, Face::Rear),
        ] {
            let (first, last) = if matches!(face, Face::Rear) {
                (mm(70), p.height - mm(70))
            } else {
                (mm(40), p.depth - p.thickness - mm(40))
            };
            let gaps = ((last - first).0 + 239999) / 240000;
            let holes = (0..=gaps)
                .map(|k| [x, first + Um((last - first).0 * k / gaps)])
                .collect();
            out.push(Joint {
                through,
                into: i,
                face,
                holes,
            })
        }
    }
    out
}
/// Face-mounted hinge axes in the middle of the reveal, 2 mm ahead of the front.
/// Opposite hands use staggered stations so two leaves can share a divider.
#[derive(Clone, Debug)]
pub struct Fittings {
    pub support: usize,
    pub hand: Hand,
    pub pivot_x: Um,
    pub stations: Vec<Um>,
    pub pull: Pull,
}
pub fn fittings(panel: &Panel) -> Option<Fittings> {
    let (support, hand) = match panel.role {
        Role::Front { support, hand, .. } => (support, hand),
        Role::Door { bay, hand } => (bay + 1 + usize::from(hand == Hand::Right), hand),
        _ => return None,
    };
    let [w, h, _] = panel.size;
    let right = hand == Hand::Right;
    let inset = if right { mm(75) } else { mm(38) };
    let pivot_x = panel.origin[0]
        + if right {
            w + Um(REVEAL.0 / 2)
        } else {
            Um(-REVEAL.0 / 2)
        };
    Some(Fittings {
        support,
        hand,
        pivot_x,
        stations: {
            let count = hinge_count(h) as i64;
            (0..count)
                .map(|i| inset + Um((h - inset - inset).0 * i / (count - 1)))
                .collect()
        },
        pull: Pull::new(Handle::default(), w, h, hand).ok()?,
    })
}
fn spaced(x: Um, start: Um, end: Um) -> Vec<[Um; 2]> {
    let gaps = ((end - start).0 + 239999) / 240000;
    (0..=gaps)
        .map(|i| [x, start + Um((end - start).0 * i / gaps)])
        .collect()
}
/// Two angle brackets per butt joint at fixed offsets from the board's front.
#[derive(Clone, Debug)]
pub struct Connection {
    pub panel: usize,
    pub support: usize,
    pub end: &'static str,
    pub offsets: [Um; 2],
}
pub fn connections(parts: &[Panel]) -> Result<Vec<Connection>, String> {
    let mut out = vec![];
    for (panel, p) in parts.iter().enumerate() {
        let axis = match p.role {
            Role::Shelf => 0,
            Role::Divider => 1,
            _ => continue,
        };
        let cross = 1 - axis;
        for high in [false, true] {
            let support = parts
                .iter()
                .position(|q| {
                    let mate = if axis == 0 {
                        matches!(q.role, Role::Upright | Role::Divider)
                    } else {
                        matches!(q.role, Role::Shelf | Role::Top | Role::Bottom)
                    };
                    mate && q.origin[cross] <= p.origin[cross]
                        && q.origin[cross] + q.size[cross] >= p.origin[cross] + p.size[cross]
                        && if high {
                            p.origin[axis] + p.size[axis] == q.origin[axis]
                        } else {
                            q.origin[axis] + q.size[axis] == p.origin[axis]
                        }
                })
                .ok_or_else(|| format!("{} needs a support at both ends", p.name))?;
            let end = match (axis, high) {
                (0, false) => "left",
                (0, true) => "right",
                (_, false) => "bottom",
                _ => "top",
            };
            out.push(Connection {
                panel,
                support,
                end,
                offsets: [mm(45), p.size[2] - mm(45)],
            });
        }
    }
    Ok(out)
}
#[test]
fn head_centres_use_the_drilled_surface() {
    let board = Panel {
        name: "Test".into(),
        role: Role::Back,
        origin: [mm(30), mm(1000), mm(12)],
        size: [mm(600), mm(300), mm(180)],
    };
    for (face, expected) in [
        (Face::Rear, [Um(120123), mm(55), mm(0)]),
        (Face::Upper, [Um(120123), mm(300), mm(125)]),
        (Face::Underside, [Um(120123), mm(0), mm(125)]),
    ] {
        let j = Joint {
            through: 0,
            into: 1,
            face,
            holes: vec![[Um(150123), mm(55)]],
        };
        assert_eq!(j.head_centres(&board).next(), Some(expected));
    }
}
