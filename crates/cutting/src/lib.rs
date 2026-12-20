//! Grain-locked guillotine packing. Use distinct blank orders or grouped orders for doors.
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
/// Pack each board specification independently, keeping the original part IDs.
pub fn optimize(p: &Project, parts: &[Panel]) -> Result<Layout, String> {
    if p.boards.is_empty() {
        return pack_stock(p, parts);
    }
    let mut batches: Vec<(Board, Vec<usize>)> = vec![];
    for (i, b) in parts.iter().enumerate() {
        let board = p.panel_board(b);
        if let Some((_, ids)) = batches.iter_mut().find(|(k, _)| *k == board) {
            ids.push(i)
        } else {
            batches.push((board, vec![i]));
        }
    }
    let mut result = Layout {
        placements: vec![],
        sheets: 0,
        waste_um2: 0,
    };
    for (_, ids) in batches {
        let subset: Vec<_> = ids.iter().map(|&i| parts[i].clone()).collect();
        let plan = pack_stock(p, &subset)?;
        for mut v in plan.placements {
            v.part = ids[v.part];
            v.sheet += result.sheets;
            result.placements.push(v);
        }
        result.sheets += plan.sheets;
        result.waste_um2 += plan.waste_um2;
    }
    Ok(result)
}
fn pack_stock(p: &Project, parts: &[Panel]) -> Result<Layout, String> {
    if parts.is_empty() || parts.len() > MAX_PARTS {
        return Err("Expected 1–128 cabinet panels".into());
    }

    // Door widths may differ by one micrometre after pitch division.
    let mut kinds = Vec::new();
    for b in parts {
        if !kinds.contains(&b.blank()) {
            kinds.push(b.blank())
        }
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
    if kinds.len() > 5 {
        for axis in 0..2 {
            for reverse in [false, true] {
                let mut ids: Vec<_> = (0..parts.len()).collect();
                ids.sort_by_key(|&i| {
                    let dims = parts[i].blank();
                    (
                        std::cmp::Reverse(dims[axis]),
                        if reverse {
                            -dims[1 - axis].0
                        } else {
                            dims[1 - axis].0
                        },
                    )
                });
                orders.push(ids);
            }
        }
        let mut ids: Vec<_> = (0..parts.len()).collect();
        ids.sort_by_key(|&i| {
            let [a, b] = parts[i].blank();
            std::cmp::Reverse(a.0 * b.0)
        });
        orders.push(ids);
    } else if parts.len() <= 10 && kinds.len() <= 3 {
        enumerate(parts, &mut vec![], &mut orders);
    } else {
        // At most 5! grouped orders. Also try interleaving by decreasing width and height.
        let mut sample = vec![];
        for dims in &kinds {
            if let Some(b) = parts.iter().find(|b| b.blank() == *dims) {
                sample.push(b.clone());
            }
        }
        let mut permutations = vec![];
        enumerate(&sample, &mut vec![], &mut permutations);
        for perm in permutations {
            let mut ids: Vec<_> = (0..parts.len()).collect();
            ids.sort_by_key(|&i| perm.iter().position(|&k| kinds[k] == parts[i].blank()));
            orders.push(ids);
        }
        for axis in 0..2 {
            let mut ids: Vec<_> = (0..parts.len()).collect();
            ids.sort_by_key(|&i| std::cmp::Reverse(parts[i].blank()[axis]));
            orders.push(ids);
        }
    }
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
