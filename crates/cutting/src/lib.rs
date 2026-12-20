//! Grain-locked guillotine packing. Try every distinct blank ordering in parallel.
//! Rank by sheet count then total strip width, with stable candidate tie breaking.
use model::*;
use rayon::prelude::*;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placement {
    pub part: usize,
    pub sheet: usize,
    pub x: Um,
    pub y: Um,
}
pub struct Layout {
    pub placements: Vec<Placement>,
    pub sheets: usize,
    pub waste_um2: i64,
}
struct Strip {
    sheet: usize,
    x: Um,
    y: Um,
    height: Um,
}
fn pack(p: &Project, parts: &[Panel], order: &[usize]) -> (usize, i64, Vec<Placement>) {
    let mut strips: Vec<Strip> = vec![];
    let mut ends: Vec<Um> = vec![];
    let mut out = vec![];
    for &part in order {
        let [w, h] = parts[part].blank();
        let index = strips
            .iter()
            .position(|s| s.height >= h && s.x + w <= p.sheet[0])
            .unwrap_or_else(|| {
                let sheet = ends
                    .iter()
                    .position(|&y| y + h <= p.sheet[1])
                    .unwrap_or_else(|| {
                        ends.push(mm(0));
                        ends.len() - 1
                    });
                let y = ends[sheet];
                ends[sheet] = y + h + p.kerf;
                strips.push(Strip {
                    sheet,
                    x: mm(0),
                    y,
                    height: h,
                });
                strips.len() - 1
            });
        let s = &mut strips[index];
        out.push(Placement {
            part,
            sheet: s.sheet,
            x: s.x,
            y: s.y,
        });
        s.x = s.x + w + p.kerf
    }
    (ends.len(), ends.iter().map(|y| y.0).sum(), out)
}
fn enumerate(parts: &[Panel], seq: &mut Vec<usize>, all: &mut Vec<Vec<usize>>) {
    if seq.len() == parts.len() {
        all.push(seq.clone());
        return;
    }
    for i in 0..parts.len() {
        if seq.contains(&i)
            || (0..i).any(|j| !seq.contains(&j) && parts[i].blank() == parts[j].blank())
        {
            continue;
        }
        seq.push(i);
        enumerate(parts, seq, all);
        seq.pop();
    }
}
pub fn optimize(p: &Project, parts: &[Panel]) -> Result<Layout, String> {
    if parts.is_empty() || parts.len() > 10 {
        return Err("Expected 1–10 TV stand panels".into());
    }

    // Bound the permutation search to the three blanks of this product family.
    let mut kinds = Vec::new();
    for b in parts {
        if !kinds.contains(&b.blank()) {
            kinds.push(b.blank())
        }
    }
    if kinds.len() > 3 {
        return Err("Expected at most three blank sizes".into());
    }
    let mut area = 0;
    for b in parts {
        let [w, h] = b.blank();
        if w > p.sheet[0] || h > p.sheet[1] {
            return Err(format!("{} exceeds stock with grain locked", b.name));
        }
        area += w.0 * h.0
    }
    let mut orders = vec![];
    enumerate(parts, &mut vec![], &mut orders);
    let (sheets, _, placements) = orders
        .par_iter()
        .map(|o| pack(p, parts, o))
        .min_by_key(|r| (r.0, r.1))
        .ok_or("No packing")?;
    if placements.iter().any(|v| !contained(p, &parts[v.part], v)) {
        return Err("Layout outside stock".into());
    }
    Ok(Layout {
        placements,
        sheets,
        waste_um2: sheets as i64 * p.sheet[0].0 * p.sheet[1].0 - area,
    })
}
/// Exact integer bounding rectangles used to verify containment.
pub fn contained(p: &Project, b: &Panel, v: &Placement) -> bool {
    use geo::{Contains, Coord, Rect};
    let [w, h] = b.blank();
    let stock = Rect::new(
        Coord { x: 0, y: 0 },
        Coord {
            x: p.sheet[0].0,
            y: p.sheet[1].0,
        },
    );
    stock.contains(&Rect::new((v.x.0, v.y.0), ((v.x + w).0, (v.y + h).0)))
}
