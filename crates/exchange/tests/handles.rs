use model::*;
use std::fs;

#[test]
fn mixed_handles_follow_doors_in_shop_files() -> Result<(), Box<dyn std::error::Error>> {
    let p: Project = serde_json::from_str(include_str!("../../../examples/handles.json"))?;
    let job = manufacturing::plan(&p)?;
    assert_eq!(job.swing_limit, 85);
    let tmp = tempfile::tempdir()?;
    let output = tmp.path().join("handles");
    exchange::export(&output, &job)?;
    assert_eq!(exchange::load(&output.join("project.json"))?, p);
    let csv = fs::read_to_string(output.join("fittings.csv"))?;
    let order = fs::read_to_string(output.join("order.txt"))?;
    let gltf: gltf_json::Root = serde_json::from_slice(&fs::read(output.join("stand.gltf"))?)?;
    let mut total = 0;
    for step in &job.graph.steps {
        let Some(f) = &step.fittings else { continue };
        let door = &job.parts[step.part];
        let Role::Front { opening, .. } = door.role else {
            panic!("expected a cabinet door")
        };
        let spec = match opening {
            0 => p.handle,
            1 | 2 => p.cabinet.as_ref().unwrap().cells[opening].handle.unwrap(),
            _ => panic!("unexpected door"),
        };
        assert_eq!(f.pull.handle, spec);
        let qty = if opening == 1 { 1 } else { 2 };
        assert_eq!(f.pull.holes.len(), qty);
        if qty == 2 {
            let [a, b] = [f.pull.holes[0], f.pull.holes[1]];
            assert_eq!(
                [b[0] - a[0], b[1] - a[1]],
                if opening == 0 {
                    [mm(0), mm(160)]
                } else {
                    [mm(128), mm(0)]
                }
            );
        }
        let label = spec.description();
        assert!(order.contains(&format!("{}  /  {label}", door.name)));
        let row = csv
            .lines()
            .find(|row| row.starts_with(&format!("{},", door.name)))
            .unwrap();
        assert!(row.contains(&label));
        let svg = fs::read_to_string(output.join(format!(
            "{}.svg",
            door.name.to_lowercase().replace(' ', "-")
        )))?;
        let [w, h, _] = door.size;
        assert!(svg.contains(&format!("viewBox=\"0 0 {w} {h}\"")));
        assert_eq!(svg.matches("<circle ").count(), qty);
        let name = format!("{} pivot", door.name);
        let pivot = gltf
            .nodes
            .iter()
            .find(|n| n.name.as_ref() == Some(&name))
            .unwrap();
        let children: Vec<_> = pivot
            .children
            .as_ref()
            .unwrap()
            .iter()
            .map(|id| &gltf.nodes[id.value()])
            .collect();
        let screws: Vec<_> = children
            .iter()
            .filter(|n| n.name.as_deref() == Some("Pull screw"))
            .collect();
        assert_eq!(screws.len(), qty);
        for (&[x, y], screw) in f.pull.holes.iter().zip(screws) {
            assert!(row.contains(&format!("{x} {y}")));
            assert!(svg.contains(&format!("cx=\"{x}\"")));
            assert!(svg.contains(&format!("cy=\"{}\"", h - y)));
            let [u, v, z] = screw.translation.unwrap();
            assert!((u - (door.origin[0] + x - f.pivot_x).0 as f32 / 1e6).abs() < 1e-6);
            assert!((v - y.0 as f32 / 1e6).abs() < 1e-6);
            assert!(z < 0.);
        }
        let pieces: Vec<_> = children
            .iter()
            .filter(|n| n.name.as_ref() == Some(&label))
            .collect();
        assert_eq!(pieces.len(), f.pull.pieces.len());
        for piece in pieces {
            let mesh = &gltf.meshes[piece.mesh.unwrap().value()];
            assert_eq!(
                mesh.primitives[0].material.unwrap().value(),
                [1, 4, 5][spec.finish.index()]
            );
        }
        total += qty;
    }
    assert_eq!(total, 9);
    Ok(())
}

#[test]
fn tv_handle_defaults_and_fit() -> Result<(), Box<dyn std::error::Error>> {
    let mut p: Project = serde_json::from_str(include_str!("../../../examples/deco.json"))?;
    assert_eq!(p.handle, Handle::default());
    for style in [
        PullStyle::Square,
        PullStyle::Round,
        PullStyle::TBar,
        PullStyle::Bridge,
        PullStyle::Deco,
    ] {
        p.handle.style = style;
        let job = manufacturing::plan(&p)?;
        assert_eq!(job.swing_limit, 90);
        for f in job.graph.steps.iter().filter_map(|s| s.fittings.as_ref()) {
            assert_eq!(f.pull.handle.style, style);
            assert_eq!(f.pull.holes.len(), if style.two_bolts() { 2 } else { 1 });
        }
    }
    for bad in [Um(i64::MAX), mm(640), mm(0), Um(96001)] {
        p.handle.pitch = bad;
        assert!(manufacturing::plan(&p).is_err());
    }
    Ok(())
}
