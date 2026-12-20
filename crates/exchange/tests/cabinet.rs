use manufacturing::plan;
use model::*;

#[test]
fn preset_and_tall_enclosure() -> Result<(), Box<dyn std::error::Error>> {
    let mut p = Project::living_room();
    let original = plan(&p)?;
    assert_eq!(
        (
            original.parts.len(),
            original.kits,
            original.hinges,
            original.brackets
        ),
        (28, 5, 10, 68)
    );
    let layout = p.cabinet.as_mut().unwrap();
    let id = layout.enclose(0, 12, Front::Pair)?;
    let enclosed = layout.cells[id];
    assert_eq!(
        enclosed.shelf_lines().collect::<Vec<_>>(),
        [167500, 335000, 510000, 670000, 830000]
    );
    let job = plan(&p)?;
    let tall: Vec<_> = job
        .parts
        .iter()
        .filter(|b| b.role.door() && b.size[1] > mm(2000))
        .collect();
    assert_eq!(tall.len(), 2);
    assert_eq!(job.hinges, 14);
    assert_eq!(
        tall[1].origin[0] - tall[0].origin[0] - tall[0].size[0],
        REVEAL
    );
    assert!(
        job.parts
            .iter()
            .filter(|b| b.role == Role::Shelf && b.origin[0] == p.thickness)
            .all(|s| s.origin[2] + s.size[2] < tall[0].origin[2])
    );
    for (i, s) in job.graph.steps.iter().enumerate() {
        assert!(
            job.graph.requires[s.part]
                .iter()
                .all(|d| job.graph.steps[..i].iter().any(|b| b.part == *d))
        );
        for j in &s.joints {
            let [w, h] = job.parts[j.through].blank();
            assert!(
                j.holes
                    .iter()
                    .all(|&[x, y]| x > mm(0) && x < w && y > mm(0) && y < h)
            );
        }
    }
    let tmp = tempfile::tempdir()?;
    let output = tmp.path().join("cabinet");
    exchange::export(&output, &job)?;
    assert_eq!(exchange::load(&output.join("project.json"))?, p);
    for (file, count) in [
        ("brackets.csv", job.brackets),
        ("placements.csv", job.parts.len()),
        ("fittings.csv", job.kits),
    ] {
        assert_eq!(
            std::fs::read_to_string(output.join(file))?.lines().count(),
            count + 1
        );
    }
    let scene: gltf_json::Root =
        serde_json::from_slice(&std::fs::read(output.join("stand.gltf"))?)?;
    assert_eq!(scene.animations[0].channels.len(), job.kits);
    Ok(())
}
#[test]
fn partial_merge_then_staggered_split() {
    let mut p = Project::living_room();
    let layout = p.cabinet.as_mut().unwrap();
    let wide = layout.merge(3, 8).unwrap();
    let wide_rect = layout.cells[wide];
    assert_eq!(wide_rect.min, [0, 335000]);
    assert_eq!(wide_rect.max, [GRID, 670000]);
    layout.split(wide, 0, 45).unwrap();
    layout.resize(0, 450000, 430000).unwrap();
    assert!(layout.resize(0, 390000, 700000).is_err());
    let job = plan(&p).unwrap();
    assert!(
        job.parts
            .iter()
            .any(|b| b.role == Role::Shelf && b.size[0] == p.width - p.thickness - p.thickness)
    );
    assert!(
        job.parts
            .iter()
            .any(|b| b.role == Role::Divider && b.size[1] < mm(1000))
    );
    assert_eq!(job.layout.placements.len(), job.parts.len());
}
#[test]
fn invalid_topology_and_door_sweep() {
    let mut p = Project::living_room();
    let layout = p.cabinet.as_mut().unwrap();
    layout.merge(0, 1).unwrap();
    let before = layout.clone();
    assert!(layout.merge(0, 2).is_err());
    assert_eq!(before, *layout);
    layout.cells[1].max[0] = u32::MAX;
    assert!(plan(&p).is_err());
    let mut grid = Cabinet::grid(&[0, 500000, GRID], &[0, GRID]);
    grid.cells[0].front = Front::Pair;
    p.width = mm(600);
    p.cabinet = Some(grid);
    assert!(plan(&p).err().unwrap().contains("swing"));
}
#[test]
fn hinges_clear_neighbour_on_shared_post() {
    let mut p = Project::living_room();
    let mut layout = Cabinet::grid(&[0, 500000, GRID], &[0, GRID]);
    layout.cells[0].front = Front::Right;
    layout.cells[1].front = Front::Left;
    p.height = mm(1400);
    p.cabinet = Some(layout);
    let a = plan(&p).unwrap();
    let hinges: Vec<_> = a
        .graph
        .steps
        .iter()
        .filter_map(|s| s.fittings.as_ref())
        .collect();
    assert_eq!(hinges[0].support, hinges[1].support);
    for x in &hinges[0].stations {
        for y in &hinges[1].stations {
            assert!((x.0 - y.0).abs() >= 32000)
        }
    }
}
