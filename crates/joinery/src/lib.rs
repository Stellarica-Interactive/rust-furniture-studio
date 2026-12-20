use model::*;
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
pub const FASTENER: &str = "4 x 45 mm countersunk wood screw";
pub fn joints(p: &Project, parts: &[Panel]) -> Vec<Joint> {
    let mut out = vec![];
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
    pub stations: [Um; 2],
    pub pull: [Um; 2],
}
pub fn fittings(panel: &Panel) -> Option<Fittings> {
    let Role::Door { bay, hand } = panel.role else {
        return None;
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
        support: bay + 1 + usize::from(right),
        hand,
        pivot_x,
        stations: [inset, h - inset],
        pull: [if right { mm(30) } else { w - mm(30) }, Um(h.0 / 2)],
    })
}
