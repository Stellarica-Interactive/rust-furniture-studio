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
    assert_eq!(model.nodes.len(), a.parts.len());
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
