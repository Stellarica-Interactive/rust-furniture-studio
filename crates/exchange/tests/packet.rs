use model::*;
use std::fs;
#[test]
fn export_round_trip() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempfile::tempdir()?;
    let output = tmp.path().join("job");
    let p = Project {
        width: Um(1400123),
        height: mm(900),
        bays: 6,
        ..Project::default()
    };
    let a = manufacturing::plan(&p)?;
    exchange::export(&output, &a)?;
    assert!(exchange::export(&output, &a).is_err());
    assert_eq!(exchange::load(&output.join("project.json"))?, p);
    for (file, rows) in [("cuts.csv", a.parts.len()), ("drilling.csv", a.screws)] {
        let csv = fs::read_to_string(output.join(file))?;
        assert_eq!(csv.lines().count(), rows + 1);
    }
    let pdf = fs::read(output.join("manual.pdf"))?;
    assert!(pdf.starts_with(b"%PDF-"));
    let model: gltf_json::Root = serde_json::from_slice(&fs::read(output.join("stand.gltf"))?)?;
    assert_eq!(model.nodes.len(), a.parts.len() + a.screws);
    assert_eq!(
        model
            .nodes
            .iter()
            .filter(|n| n.mesh.is_some_and(|id| id.value() == 0))
            .count(),
        a.parts.len()
    );
    assert_eq!(
        model
            .nodes
            .iter()
            .filter(|n| n.mesh.is_some_and(|id| id.value() == 2))
            .count(),
        a.screws
    );
    assert_eq!(model.meshes[2].primitives.len(), 2);
    assert_eq!(model.nodes[0].name.as_deref(), Some("Base"));
    let mut edges = 0;
    for i in 1..=a.layout.sheets {
        let cad = dxf::Drawing::load_file(output.join(format!("sheet-{i}.dxf")))?;
        edges += cad.entities().count();
        assert!(fs::read_to_string(output.join(format!("sheet-{i}.svg")))?.contains("<rect"));
    }
    assert_eq!(edges, 4 * a.parts.len());
    Ok(())
}
#[test]
fn reject_unknown_version() {
    let tmp = tempfile::tempdir().unwrap();
    let p = Project {
        version: 2,
        ..Default::default()
    };
    let path = tmp.path().join("bad.json");
    fs::write(&path, serde_json::to_vec(&p).unwrap()).unwrap();
    assert!(exchange::load(&path).is_err());
}

#[test]
fn supplier_offer_preserves_design() {
    let p = Project::default();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/offer.json");
    let updated = exchange::apply_offer(&path, &p).unwrap();
    assert_eq!(updated.width, p.width);
    assert_eq!(updated.sheet_cents, 8750);
    assert!(
        exchange::apply_offer(
            &path,
            &Project {
                finish: Finish::Birch,
                ..p
            }
        )
        .is_err()
    );
}

#[test]
fn six_door_packet() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempfile::tempdir()?;
    let output = tmp.path().join("doors");
    let p = Project {
        bays: 6,
        width: Um(1837123),
        doors: [
            Some(Hand::Left),
            Some(Hand::Right),
            Some(Hand::Left),
            Some(Hand::Right),
            Some(Hand::Left),
            Some(Hand::Right),
        ],
        ornament: Ornament::Sunburst,
        ..Default::default()
    };
    let plan = manufacturing::plan(&p)?;
    assert_eq!(plan.parts.len(), 16);
    assert_eq!(plan.kits, 6);
    assert_eq!(plan.layout.placements.len(), 16);
    for s in &plan.graph.steps {
        if let Some(f) = &s.fittings {
            let panel = &plan.parts[s.part];
            assert!(plan.graph.requires[s.part].contains(&f.support));
            let Role::Door { bay, .. } = panel.role else {
                panic!("missing door")
            };
            assert_eq!(
                panel.origin[0] + panel.size[0] + mm(3),
                plan.parts[bay + 2].origin[0]
            );
            assert_eq!(
                panel.origin[0],
                plan.parts[bay + 1].origin[0] + p.thickness + mm(3)
            );
        }
    }
    exchange::export(&output, &plan)?;
    assert_eq!(exchange::load(&output.join("project.json"))?, p);
    assert_eq!(
        fs::read_to_string(output.join("fittings.csv"))?
            .lines()
            .count(),
        7
    );
    let artwork = fs::read_to_string(output.join("door-6.svg"))?;
    assert_eq!(
        artwork.matches("<line ").count(),
        p.ornament.lines().len() * 2
    );
    let gltf: gltf_json::Root = serde_json::from_slice(&fs::read(output.join("stand.gltf"))?)?;
    let count = |name: &str| {
        gltf.nodes
            .iter()
            .filter(|n| n.name.as_deref() == Some(name))
            .count()
    };
    assert_eq!(count("Hinge pin"), plan.hinges);
    assert_eq!(count("Moving hinge screw"), plan.hinges * 2);
    assert_eq!(count("Fixed hinge screw"), plan.hinges * 2);
    assert_eq!(count("Pull screw"), plan.kits);
    for channel in &gltf.animations[0].channels {
        let pivot = &gltf.nodes[channel.target.node.value()];
        let children = pivot.children.as_ref().unwrap();
        let moving = children
            .iter()
            .filter(|id| gltf.nodes[id.value()].name.as_deref() == Some("Moving hinge screw"))
            .count();
        assert_eq!(moving, 4);
    }
    assert_eq!(gltf.animations[0].channels.len(), 6);
    assert_eq!(gltf.animations[0].samplers.len(), 6);
    Ok(())
}
#[test]
fn ornament_bounds() {
    for style in [Ornament::Sunburst, Ornament::Skyline, Ornament::Chevron] {
        let lines = style.lines();
        assert!((1..=48).contains(&lines.len()));
        for [a, b, c, d] in lines {
            assert_ne!((a, b), (c, d));
            assert!([a, b, c, d].iter().all(|n| (0..=1000).contains(n)));
        }
    }
}
