pub use joinery::FASTENER;
use model::*;
pub struct Plan {
    pub project: Project,
    pub parts: Vec<Panel>,
    pub stock: materials::Stock,
    pub quote: supplier::Quote,
    pub layout: cutting::Layout,
    pub graph: assembly::Graph,
    pub manual: instructions::Manual,
    pub screws: usize,
    pub kits: usize,
}
pub fn plan(p: &Project) -> Result<Plan, String> {
    let parts = constraints::solve(p)?;
    let stock = materials::stock(p)?;
    let graph = assembly::build(&parts, joinery::joints(p, &parts))?;
    let manual = instructions::generate(&parts, &graph);
    let layout = cutting::optimize(p, &parts)?;
    let screws = graph.steps.iter().map(|s| s.screws()).sum();
    let kits = graph.steps.iter().filter(|s| s.fittings.is_some()).count();
    let mut quote = supplier::quote(p, &stock, layout.sheets, screws)?;
    quote.cents += kits as u64 * u64::from(p.kit_cents);
    Ok(Plan {
        project: p.clone(),
        parts,
        stock,
        quote,
        layout,
        graph,
        manual,
        screws,
        kits,
    })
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
