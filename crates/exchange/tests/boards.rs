use manufacturing::{
    materials::{SAMPLES, Vendor, sample},
    plan,
};
use model::*;
use std::fs;

#[test]
fn supplier_variants() {
    let peca: Vec<_> = SAMPLES
        .iter()
        .filter(|s| s.vendor() == Vendor::Peca)
        .collect();
    assert_eq!(peca.len(), 19);
    for s in peca {
        for t in [8, 16, 19] {
            assert!(s.accepts(mm(t), false));
        }
        assert!(!s.accepts(mm(10), false));
        assert!(!s.accepts(mm(8), true));
    }
    let white = sample(Decor::B3768).unwrap();
    assert_eq!(white.rate(mm(10), false), Some(1350));
    assert_eq!(white.rate(mm(10), true), None);
    assert_eq!(white.rate(mm(19), true), Some(2260));
    assert_eq!(white.rate(mm(30), false), Some(2210));
    assert_eq!(sample(Decor::U708).unwrap().rate(mm(8), false), Some(1015));
    let mut p = Project::default();
    for (decor, t, edged) in [
        (Decor::M6297, 30, false),
        (Decor::Natural, 10, false),
        (Decor::U708, 8, true),
    ] {
        p.boards.insert(
            Group::Back,
            Board {
                decor,
                thickness: mm(t),
                edged,
            },
        );
        assert!(plan(&p).is_err());
    }
    p.boards.insert(
        Group::Back,
        Board {
            decor: Decor::Natural,
            thickness: mm(8),
            edged: false,
        },
    );
    p.width = mm(2801);
    p.sheet[0] = mm(2900);
    assert!(plan(&p).err().unwrap().contains("PeçaPronta"));
}

#[test]
fn mixed_cabinet_packet() -> Result<(), Box<dyn std::error::Error>> {
    let p: Project = serde_json::from_str(include_str!("../../../examples/portugal.json"))?;
    let a = plan(&p)?;
    assert!(a.quote.pending);
    assert_eq!(a.quote.items.len(), 5);
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("shop");
    exchange::export(&dir, &a)?;
    assert_eq!(p, exchange::load(&dir.join("project.json"))?);
    let model: gltf_json::Root = serde_json::from_slice(&fs::read(dir.join("stand.gltf"))?)?;
    let cuts = fs::read_to_string(dir.join("cuts.csv"))?;
    for v in &a.layout.placements {
        let b = &a.parts[v.part];
        let s = a.stock(v.part);
        assert_eq!(a.sheet_stock(v.sheet).board, s.board);
        let t = match b.role {
            Role::Upright | Role::Divider => b.size[0],
            Role::Back | Role::Front { .. } => b.size[2],
            _ => b.size[1],
        };
        assert_eq!(s.board.thickness, t);
        let [w, h] = b.blank();
        assert!(cuts.contains(&format!("{},{w},{h},{t},", b.name)));
        let n = model
            .nodes
            .iter()
            .find(|n| n.name.as_ref() == Some(&b.name))
            .unwrap();
        let mesh = &model.meshes[n.mesh.unwrap().value()];
        let material = &model.materials[mesh.primitives[0].material.unwrap().value()];
        assert_eq!(material.name.as_ref(), Some(&s.description));
    }
    assert_eq!(a.parts[0].size, [mm(2019), mm(19), mm(412)]);
    assert_eq!(a.parts[1].size, [mm(19), mm(1984), mm(412)]);
    assert_eq!(a.parts[3].size[1], mm(30));
    assert_eq!(
        a.parts
            .iter()
            .filter(|b| b.role == Role::Back)
            .map(|b| b.size[1])
            .collect::<Vec<_>>(),
        [mm(1016), mm(1017)]
    );
    assert!(
        a.parts
            .iter()
            .any(|b| b.role == Role::Shelf && b.size == [mm(761), mm(16), mm(388)])
    );
    let order = fs::read_to_string(dir.join("order.txt"))?;
    assert!(order.contains("quotes pending"));
    let request = fs::read_to_string(dir.join("pedido-pt.csv"))?;
    assert!(request.contains("Carvalho Branco;16,000;Sem orla"));
    assert!(request.contains("M4462 Innovus;30,000;4 lados"));
    assert_eq!(
        request
            .lines()
            .skip(1)
            .map(|row| row.split(';').nth(6).unwrap().parse::<usize>().unwrap())
            .sum::<usize>(),
        a.parts.len()
    );
    Ok(())
}

#[test]
fn melamine_area_and_divider_centres() -> Result<(), Box<dyn std::error::Error>> {
    let mut p: Project = serde_json::from_str(include_str!("../../../examples/melamina.json"))?;
    let a = plan(&p)?;
    assert!(!a.quote.pending);
    let top = &a.quote.items[a.stock_ids[5]];
    assert_eq!(top.stock.rate, Some(3610));
    assert_eq!(top.cents, Some((1408 * 390 * 3610u64 + 500000) / 1000000));
    p.boards.insert(
        Group::Dividers,
        Board {
            decor: Decor::Claro,
            thickness: mm(16),
            edged: false,
        },
    );
    let a = plan(&p)?;
    assert_eq!(a.parts[2].size[0], mm(16));
    assert_eq!(a.parts[4].origin[0] + mm(19), p.width);
    for j in a.graph.steps.iter().flat_map(|s| &s.joints) {
        let b = &a.parts[j.into];
        for [x, _] in &j.holes {
            assert_eq!(*x, b.origin[0] + Um(b.size[0].0 / 2));
        }
    }
    Ok(())
}
