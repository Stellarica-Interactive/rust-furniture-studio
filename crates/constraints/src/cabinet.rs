use model::*;
use std::collections::BTreeMap;

type Runs = BTreeMap<u32, Vec<(u32, u32)>>;
// A divider continues through a cross. At a T, the continuing board owns the joint.
fn runs(c: &Cabinet, axis: usize, vertical: &Runs) -> Runs {
    let mut out = Runs::new();
    for cell in &c.cells {
        let k = cell.min[axis];
        if k > 0 {
            out.entry(k)
                .or_default()
                .push((cell.min[1 - axis], cell.max[1 - axis]));
        }
    }
    for (&key, intervals) in &mut out {
        intervals.sort_unstable();
        let mut merged: Vec<(u32, u32)> = vec![];
        for &(start, end) in intervals.iter() {
            let cross = vertical
                .get(&start)
                .is_some_and(|v| v.iter().any(|&(a, b)| a < key && b > key));
            if let Some(last) = merged.last_mut()
                && last.1 == start
                && !cross
            {
                last.1 = end
            } else {
                merged.push((start, end))
            }
        }
        *intervals = merged;
    }
    out
}
pub(super) fn solve(p: &Project, c: &Cabinet) -> Result<Vec<Panel>, String> {
    c.validate()?;
    let (w, h, d, t) = (p.width, p.height, p.depth, p.gauge(Group::Case));
    if !(mm(400)..=mm(3600)).contains(&w)
        || !(mm(250)..=mm(3200)).contains(&h)
        || !(mm(240)..=mm(900)).contains(&d)
    {
        return Err("Cabinet W 400–3600, H 250–3200, D 240–900 mm".into());
    }
    let z = mm(0);
    let [ax, ay] = p.axes();
    let x = |v| ax.start(v);
    let y = |v| ay.start(v);
    let base = p.gauge(Group::Base);
    let top = p.gauge(Group::Top);
    let back = p.gauge(Group::Back);
    let front = p.gauge(Group::Doors);
    let shelf_t = ay.inner;
    let depth = d - back;
    let mut parts = vec![
        Panel {
            name: "Base".into(),
            role: Role::Bottom,
            origin: [z, z, back],
            size: [w, base, depth],
        },
        Panel {
            name: "Left".into(),
            role: Role::Upright,
            origin: [z, base, back],
            size: [t, h - base - top, depth],
        },
        Panel {
            name: "Right".into(),
            role: Role::Upright,
            origin: [w - t, base, back],
            size: [t, h - base - top, depth],
        },
        Panel {
            name: "Top".into(),
            role: Role::Top,
            origin: [z, h - top, back],
            size: [w, top, depth],
        },
    ];
    let vertical = runs(c, 0, &Runs::new());
    let horizontal = runs(c, 1, &vertical);
    for (&k, v) in &vertical {
        for &(a, b) in v {
            parts.push(Panel {
                name: format!("Divider {}", parts.len() - 3),
                role: Role::Divider,
                origin: [x(k), ay.end(a), back],
                size: [ax.inner, y(b) - ay.end(a), depth],
            });
        }
    }
    let mut shelf = 0;
    for (&k, v) in &horizontal {
        for &(a, b) in v {
            shelf += 1;
            parts.push(Panel {
                name: format!("Shelf {shelf}"),
                role: Role::Shelf,
                origin: [ax.end(a), y(k), back],
                size: [x(b) - ax.end(a), shelf_t, depth],
            });
        }
    }
    // Horizontal backing strips keep a tall case within standard sheet widths.
    let backing = p.board(Group::Back);
    let sample = materials::sample(backing.decor);
    let max_width = match sample.map(|s| s.vendor()) {
        Some(materials::Vendor::Peca) => p.sheet[1].min(mm(2000)),
        Some(materials::Vendor::Fabrica) => p.sheet[1].min(mm(1300)),
        _ => p.sheet[1],
    };
    // Balance whole millimetres between cut-to-size strips. Preserve an
    // explicitly fractional overall height without rounding it to fit.
    let unit = if sample.is_some() && h.0 % 1000 == 0 {
        1000
    } else {
        1
    };
    let capacity = max_width.0 / unit * unit;
    let strips = (h.0 + capacity - 1) / capacity;
    let boundary = |i| Um(h.0 / unit * i / strips * unit);
    for i in 0..strips {
        let low = boundary(i);
        parts.push(Panel {
            name: format!("Back {}", i + 1),
            role: Role::Back,
            origin: [z, low, z],
            size: [w, boundary(i + 1) - low, back],
        });
    }
    let mut door = 0;
    let mut solids = parts.len();
    for (i, &cell) in c.cells.iter().enumerate() {
        let [width, height] = [ax.clear(cell, 0), ay.clear(cell, 1)];
        let layers = i64::from(cell.shelves) + 1;
        if width < mm(120) || height.0 - (layers - 1) * shelf_t.0 < layers * 100000 {
            return Err(format!(
                "Opening {} needs 120 mm width and 100 mm clearance per shelf",
                i + 1
            ));
        }
        let x0 = ax.end(cell.min[0]);
        let y0 = ay.end(cell.min[1]);
        let mut bottom = y0;
        for level in cell.shelf_lines() {
            if y(level) - bottom < mm(100) {
                return Err(format!(
                    "Opening {} needs 100 mm clearance below each shelf",
                    i + 1
                ));
            }
            bottom = ay.end(level);
            shelf += 1;
            parts.push(Panel {
                name: format!("Shelf {shelf}"),
                role: Role::Shelf,
                origin: [x0, y(level), back],
                size: [width, shelf_t, depth - front - mm(5)],
            });
            solids += 1;
        }
        if y(cell.max[1]) - bottom < mm(100) {
            return Err(format!("Opening {} needs 100 mm top clearance", i + 1));
        }
        let hands: &[Hand] = match cell.front {
            Front::Open => &[],
            Front::Pair => &[Hand::Left, Hand::Right],
            Front::Left => &[Hand::Left],
            Front::Right => &[Hand::Right],
        };
        for &hand in hands {
            let right = hand == Hand::Right;
            let edge = if right { x0 + width } else { x(cell.min[0]) };
            let support = parts
                .iter()
                .position(|b| {
                    matches!(b.role, Role::Upright | Role::Divider)
                        && b.origin[0] == edge
                        && b.origin[1] <= y0
                        && b.origin[1] + b.size[1] >= y0 + height
                })
                .ok_or("Missing continuous hinge support")?;
            let available = width - REVEAL - REVEAL;
            let (start, length) = if hands.len() == 1 {
                (x0 + REVEAL, available)
            } else {
                let total = available - REVEAL;
                let left = Um(total.0 / 2);
                if right {
                    (x0 + REVEAL + left + REVEAL, total - left)
                } else {
                    (x0 + REVEAL, left)
                }
            };
            if length < mm(114) || height < mm(206) {
                return Err(format!(
                    "Opening {} needs 206 mm height and 114 mm per leaf plus gaps",
                    i + 1
                ));
            }
            // With a pair, each free rear corner may consume at most half the centre gap.
            // Compare squared radii to avoid rounding the swept envelope.
            let gap = if hands.len() == 2 {
                Um(REVEAL.0 / 2)
            } else {
                REVEAL
            };
            if !super::swing_fits(length, front, gap) {
                return Err(format!(
                    "Opening {} has insufficient swing clearance. Use a thinner front or wider leaf.",
                    i + 1
                ));
            }
            door += 1;
            let dh = height - REVEAL - REVEAL;
            parts.push(Panel {
                name: format!("Door {door}"),
                role: Role::Front {
                    support,
                    hand,
                    opening: i,
                },
                origin: [start, y0 + REVEAL, d - front],
                size: [length, dh, front],
            });
            solids += 2 + 2 * hinge_count(dh);
        }
    }
    if parts.len() > MAX_PARTS || solids > MAX_SOLIDS {
        return Err("Layout exceeds 128 boards or 256 preview solids".into());
    }
    Ok(parts)
}
