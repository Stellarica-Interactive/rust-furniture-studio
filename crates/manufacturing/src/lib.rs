pub use joinery::{FASTENER, HEAD_RADIUS, PLATE_OFFSETS, PLATE_RADIUS};
pub use materials;
use model::*;
pub struct Plan {
    pub project: Project,
    pub parts: Vec<Panel>,
    pub stock_ids: Vec<usize>,
    pub quote: supplier::Quote,
    pub layout: cutting::Layout,
    pub graph: assembly::Graph,
    pub manual: instructions::Manual,
    pub screws: usize,
    pub kits: usize,
    pub hinges: usize,
    pub brackets: usize,
    pub swing_limit: u8,
}
impl Plan {
    pub fn stock(&self, part: usize) -> &materials::Stock {
        &self.quote.items[self.stock_ids[part]].stock
    }
    pub fn sheet_stock(&self, sheet: usize) -> &materials::Stock {
        let v = self
            .layout
            .placements
            .iter()
            .find(|v| v.sheet == sheet)
            .expect("planned sheet has placements");
        self.stock(v.part)
    }
}
pub fn plan(p: &Project) -> Result<Plan, String> {
    let parts = constraints::solve(p)?;

    let mut graph = assembly::build(&parts, joinery::joints(p, &parts))?;
    let swing_limit = configure_handles(p, &parts, &mut graph)?;
    let manual = instructions::generate(&parts, &graph);
    let layout = cutting::optimize(p, &parts)?;
    let screws = graph.steps.iter().map(|s| s.screws()).sum();
    let kits = graph.steps.iter().filter(|s| s.fittings.is_some()).count();
    let brackets = graph
        .steps
        .iter()
        .map(|s| s.connections.len() * 2)
        .sum::<usize>();
    let hinges = graph
        .steps
        .iter()
        .filter_map(|s| s.fittings.as_ref())
        .map(|f| f.stations.len())
        .sum();
    let mut items: Vec<supplier::Purchase> = vec![];
    let mut stock_ids = vec![0; parts.len()];
    let mut notes = vec![];
    for b in &parts {
        let board = p.panel_board(b);
        if !items.iter().any(|it| it.stock.board == board) {
            items.push(supplier::Purchase {
                stock: materials::resolve(p, board)?,
                sheets: 0,
                area_um2: 0,
                cents: None,
            });
        }
    }
    let mut counted = vec![false; layout.sheets];
    for v in &layout.placements {
        let b = &parts[v.part];
        let board = p.panel_board(b);
        let id = items
            .iter()
            .position(|it| it.stock.board == board)
            .expect("registered stock");
        stock_ids[v.part] = id;
        let item = &mut items[id];
        let [w, h] = b.blank();
        supplier::check_piece(&item.stock, &b.name, [w, h], &mut notes)?;
        item.area_um2 += (w.0 * h.0) as u64;
        if !counted[v.sheet] {
            item.sheets += 1;
            counted[v.sheet] = true;
        }
    }
    let mut quote = supplier::quote(p, items, screws, notes)?;
    quote.cents += kits as u64 * u64::from(p.kit_cents);
    if let Some(c) = &p.cabinet {
        quote.cents += brackets as u64 * u64::from(c.bracket_cents);
    }
    Ok(Plan {
        project: p.clone(),
        parts,
        stock_ids,
        quote,
        layout,
        graph,
        manual,
        screws,
        kits,
        hinges,
        brackets,
        swing_limit,
    })
}
fn configure_handles(
    p: &Project,
    parts: &[Panel],
    graph: &mut assembly::Graph,
) -> Result<u8, String> {
    let mut solids = parts.len();
    for s in &mut graph.steps {
        let Some(f) = &mut s.fittings else { continue };
        let b = &parts[s.part];
        let handle = match b.role {
            Role::Front { opening, .. } => p
                .cabinet
                .as_ref()
                .and_then(|c| c.cells[opening].handle)
                .unwrap_or(p.handle),
            _ => p.handle,
        };
        f.pull = joinery::Pull::new(handle, b.size[0], b.size[1], f.hand)
            .map_err(|e| format!("{}: {e}", b.name))?;
        solids += 2 * f.stations.len() + f.pull.pieces.len();
    }
    if solids > MAX_SOLIDS {
        return Err("Too many handle and panel solids. Use simpler pulls or fewer doors.".into());
    }
    let mut limit = 90;
    for s in &graph.steps {
        let Some(f) = &s.fittings else { continue };
        let b = &parts[s.part];
        if graph.steps.iter().any(|other| {
            let Some(g) = &other.fittings else {
                return false;
            };
            let c = &parts[other.part];
            g.support == f.support
                && g.hand != f.hand
                && b.origin[1] < c.origin[1] + c.size[1]
                && c.origin[1] < b.origin[1] + b.size[1]
        }) {
            limit = limit.min(
                f.pull
                    .shared_limit(f.pivot_x - b.origin[0], parts[f.support].size[0]),
            );
        }
    }
    if limit == 0 {
        return Err("Handles share a swing path. Change hinge side or pull.".into());
    }
    Ok(limit)
}
#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    #[test]
    fn invalid() {
        for width in [Um(i64::MAX), mm(0), mm(2600)] {
            assert!(
                plan(&Project {
                    width,
                    ..Default::default()
                })
                .is_err()
            )
        }
    }

    #[test]
    fn default_drilling_and_sequence() {
        let a = plan(&Project::default()).unwrap();
        assert_eq!(
            (a.parts.len(), a.screws, a.layout.sheets, a.quote.cents),
            (7, 36, 2, 19288)
        );
        let mut built = vec![];
        for step in &a.graph.steps {
            assert!(
                a.graph.requires[step.part]
                    .iter()
                    .all(|i| built.contains(i))
            );
            built.push(step.part);
            for joint in &step.joints {
                let upright = &a.parts[joint.into];
                assert!(built.contains(&joint.into) && built.contains(&joint.through));
                for [x, y] in &joint.holes {
                    assert_eq!(*x, upright.origin[0] + Um(9000));
                    assert!(*y >= mm(40) && *y <= mm(390));
                }
            }
        }
        assert_eq!(
            a.layout.placements,
            plan(&a.project).unwrap().layout.placements
        );
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]
        #[test]
        fn fit(w in 1_100_000i64..=2_440_000, n in 1u8..=6, k in 0i64..=10000,
               h in 250_000i64..=900_000, t in 7500i64..=11000) {
            let p = Project {width: Um(w), bays: n, kerf: Um(k), height: Um(h),
                             thickness: Um(2*t), ..Default::default()};
            let a = plan(&p).unwrap();
            let side = &a.parts[n as usize + 1];
            prop_assert_eq!(side.origin[0] + side.size[0], p.width);
            prop_assert_eq!(a.layout.placements.len(), a.parts.len());
            for (i,x) in a.layout.placements.iter().enumerate() {
                prop_assert!(cutting::contained(&p, &a.parts[x.part], x));
                let [u,v] = a.parts[x.part].blank();
                for y in &a.layout.placements[..i] {
                    prop_assert_ne!(x.part, y.part);
                    let [l,h] = a.parts[y.part].blank();
                    prop_assert!(x.sheet != y.sheet || x.x+u+p.kerf <= y.x ||
                                 y.x+l+p.kerf <= x.x || x.y+v+p.kerf <= y.y ||
                                 y.y+h+p.kerf <= x.y);
                }
            }
        }
    }
}
