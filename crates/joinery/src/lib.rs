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
            (parts.len() - 2, Face::Upper),
            (parts.len() - 1, Face::Rear),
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
