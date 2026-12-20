//! Project and shop packet I/O. Export into a new directory to avoid overwriting jobs.
use manufacturing::{FASTENER, Plan};
use model::*;
use serde_json::json;
use std::{fs, path::Path};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn apply_offer(path: &Path, p: &Project) -> Result<Project> {
    let offer: supplier::Offer = serde_json::from_slice(&fs::read(path)?)?;
    let updated = offer.apply(p)?;
    manufacturing::plan(&updated)?;
    Ok(updated)
}

pub fn load(path: &Path) -> Result<Project> {
    let p: Project = serde_json::from_slice(&fs::read(path)?)?;
    manufacturing::plan(&p)?;
    Ok(p)
}
pub fn save(path: &Path, p: &Project) -> Result<()> {
    manufacturing::plan(p)?;
    fs::write(path, serde_json::to_vec_pretty(p)?)?;
    Ok(())
}
pub fn export(dir: &Path, a: &Plan) -> Result<()> {
    fs::create_dir(dir)?;
    let p = &a.project;
    save(&dir.join("project.json"), p)?;
    let mut cuts = String::from("panel,grain_mm,cross_mm,thickness_mm,sheet,x_mm,y_mm\n");
    let mut drill = String::from(
        "step,through,into,face,x_from_cabinet_left_mm,from_front_or_base_for_rear_mm\n",
    );
    let mut pages = vec![];
    let mut first = vec![
        format!(
            "TV stand   /   {} x {} x {} mm   (W x H x D)",
            p.width, p.height, p.depth
        ),
        format!(
            "{} sheets of {}   /   {} x {}   /   kerf {}",
            a.layout.sheets, a.stock.description, p.sheet[0], p.sheet[1], p.kerf
        ),
        format!("{} x {}", a.screws, FASTENER),
        format!("Tools: {}", a.manual.tools.join(", ")),
        "Cut schedule    /    grain x cross in mm    /    X,Y from sheet top left".into(),
    ];
    for v in &a.layout.placements {
        let b = &a.parts[v.part];
        let [w, h] = b.blank();
        cuts.push_str(&format!(
            "{},{w},{h},{},{},{},{}\n",
            b.name,
            p.thickness,
            v.sheet + 1,
            v.x,
            v.y
        ));
        first.push(format!(
            "Sheet {}    {:12}   {w} x {h}    at {}, {}",
            v.sheet + 1,
            b.name,
            v.x,
            v.y
        ))
    }
    first.extend([
        "".into(),
        "Assembly    /    Keep the cabinet left edge marked on all faces.".into(),
    ]);
    for (i, s) in a.manual.steps.iter().enumerate() {
        first.push(format!("{}. {s}", i + 1))
    }
    first.extend([
        "".into(),
        "Use the drilling schedule before fastening. Test the joint on scrap.".into(),
        "Clearance drill through outer panel, countersink flush. Pilot into mating edge.".into(),
        "Match pilot to screw root and stock. Set depth stop for 45 mm less panel thickness."
            .into(),
        "Check stock thickness, span, loading and anti-tip restraint before use. No load rating."
            .into(),
    ]);
    pages.push(first);
    for (i, s) in a.graph.steps.iter().enumerate() {
        if s.joints.is_empty() {
            continue;
        }
        let mut lines =
            vec![format!("Step {}    /    {}",i+1,a.manual.steps[i]),
 "All dimensions in mm. X always measured from the cabinet's left as seen from FRONT.".into(),
 "On rear face measure up from base. On top and underside measure back from front.".into()];
        for j in &s.joints {
            let from = &a.parts[j.through].name;
            let into = &a.parts[j.into].name;
            lines.push(format!(
                "{from} ({:?}) into {into}    /    X, offset",
                j.face
            ));
            for [x, y] in &j.holes {
                drill.push_str(&format!("{},{from},{into},{:?},{x},{y}\n", i + 1, j.face));
                lines.push(format!("      {x}, {y}"))
            }
        }
        pages.push(lines);
    }
    fs::write(dir.join("cuts.csv"), cuts)?;
    fs::write(dir.join("drilling.csv"), drill)?;
    fs::write(
        dir.join("order.txt"),
        format!(
            "{}\n{} sheets {} x {} mm @ {} cents\n{} x {} @ {} cents\nTotal {} cents\n",
            a.quote.item,
            a.layout.sheets,
            p.sheet[0],
            p.sheet[1],
            p.sheet_cents,
            a.screws,
            FASTENER,
            p.screw_cents,
            a.quote.cents
        ),
    )?;
    fs::write(dir.join("manual.pdf"), pdf(pages, a))?;
    fs::write(dir.join("stand.gltf"), gltf(a)?)?;
    for sheet in 0..a.layout.sheets {
        drawing(dir, a, sheet)?
    }
    Ok(())
}
fn pdf(pages: Vec<Vec<String>>, a: &Plan) -> Vec<u8> {
    use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};
    let mut doc = Pdf::new();
    let tree = Ref::new(2);
    let font = Ref::new(3);
    doc.catalog(Ref::new(1)).pages(tree);
    doc.type1_font(font).base_font(Name(b"Helvetica"));
    let ids: Vec<_> = (0..pages.len())
        .map(|i| Ref::new(4 + i as i32 * 2))
        .collect();
    doc.pages(tree)
        .kids(ids.iter().copied())
        .count(ids.len() as i32);
    for (i, lines) in pages.iter().enumerate() {
        let id = Ref::new(5 + i as i32 * 2);
        let mut page = doc.page(ids[i]);
        page.media_box(Rect::new(0., 0., 595., 842.))
            .parent(tree)
            .contents(id);
        page.resources().fonts().pair(Name(b"F"), font);
        page.finish();
        let mut c = Content::new();
        c.set_fill_rgb(0.06, 0.25, 0.24)
            .rect(35., 769., 525., 40.)
            .fill_nonzero();
        let header = format!(
            "FURNITURE STUDIO     /     WORKSHOP                                {:02}    /    {:02}",
            i + 1,
            pages.len()
        );
        for (row, line) in std::iter::once(&header).chain(lines).enumerate() {
            let (size, baseline) = if row == 0 {
                c.set_fill_rgb(1., 1., 1.);
                (13., 784.)
            } else {
                c.set_fill_rgb(0.07, 0.14, 0.18);
                (9.5, 761. - row as f32 * 14.)
            };
            c.begin_text()
                .set_font(Name(b"F"), size)
                .next_line(46., baseline)
                .show(Str(line.as_bytes()))
                .end_text();
        }
        // Every fastened step has a single through panel, with coordinates in the
        // marked cabinet frame. Do not mirror the rear when laying out the holes.
        if let Some(step) = i
            .checked_sub(1)
            .and_then(|n| a.graph.steps.iter().filter(|s| !s.joints.is_empty()).nth(n))
        {
            let panel = &a.parts[step.joints[0].through];
            let [w, h] = panel.blank().map(|u| u.0 as f32);
            let scale = (495. / w).min((695. - lines.len() as f32 * 14.) / h);
            let x0 = 297.5 - w * scale / 2.;
            c.set_fill_rgb(0.88, 0.93, 0.92)
                .rect(x0, 60., w * scale, h * scale)
                .fill_nonzero();
            c.set_fill_rgb(0.06, 0.25, 0.24);
            for [x, y] in step.joints.iter().flat_map(|j| &j.holes) {
                c.rect(
                    x0 + x.0 as f32 * scale - 1.6,
                    60. + y.0 as f32 * scale - 1.6,
                    3.2,
                    3.2,
                )
                .fill_nonzero();
            }
            let edge = if panel.role == Role::Back {
                "base"
            } else {
                "front"
            };
            let caption = format!(
                "{}    /    lower left of diagram = cabinet left at {}    /    schematic only",
                panel.name, edge
            );
            c.begin_text()
                .set_font(Name(b"F"), 9.)
                .next_line(48., 40.)
                .show(Str(caption.as_bytes()))
                .end_text();
        }
        doc.stream(id, &c.finish());
    }
    doc.finish()
}
fn drawing(dir: &Path, a: &Plan, sheet: usize) -> Result<()> {
    use dxf::{
        Drawing, Point,
        entities::{Entity, EntityType, Line},
    };
    use svg::node::element::{Rectangle, Text};
    let mut cad = Drawing::new();
    cad.header.version = dxf::enums::AcadVersion::R2000;
    cad.header.default_drawing_units = dxf::enums::Units::Millimeters;
    let [w, h] = a.project.sheet;
    let mut doc = svg::Document::new()
        .set("width", format!("{w}mm"))
        .set("height", format!("{h}mm"))
        .set("viewBox", format!("0 0 {w} {h}"));
    for v in a.layout.placements.iter().filter(|v| v.sheet == sheet) {
        let b = &a.parts[v.part];
        let [l, d] = b.blank();
        let (x, y) = (v.x, v.y);
        doc = doc
            .add(
                Rectangle::new()
                    .set("x", x.to_string())
                    .set("y", y.to_string())
                    .set("width", l.to_string())
                    .set("height", d.to_string())
                    .set("stroke", "#205554")
                    .set("fill", "#e2efe9"),
            )
            .add(
                Text::new(&b.name)
                    .set("x", (x + mm(10)).to_string())
                    .set("y", (y + mm(30)).to_string())
                    .set("font-size", 20),
            )
            .add(
                Text::new(format!("{l} x {d}"))
                    .set("x", (x + mm(10)).to_string())
                    .set("y", (y + mm(52)).to_string())
                    .set("font-size", 14),
            );
        let pt = |u: Um, v: Um| Point::new(u.0 as f64 / 1000., (h - v).0 as f64 / 1000., 0.);
        let corners = [
            pt(x, y),
            pt(x + l, y),
            pt(x + l, y + d),
            pt(x, y + d),
            pt(x, y),
        ];
        for edge in corners.windows(2) {
            let mut e = Entity::new(EntityType::Line(Line::new(
                edge[0].clone(),
                edge[1].clone(),
            )));
            e.common.layer = b.name.replace(' ', "_");
            cad.add_entity(e);
        }
    }
    let file = dir.join(format!("sheet-{}", sheet + 1));
    svg::save(file.with_extension("svg"), &doc)?;
    cad.save_file(file.with_extension("dxf"))?;
    Ok(())
}
fn gltf(a: &Plan) -> Result<Vec<u8>> {
    use base64::prelude::*;
    // One outward-wound indexed unit cube, instanced in metres.
    let mut bytes = Vec::new();
    for i in 0..8 {
        for axis in 0..3 {
            bytes.extend_from_slice(&(((i >> axis) & 1) as f32).to_le_bytes())
        }
    }
    bytes.extend_from_slice(&[
        0, 2, 1, 1, 2, 3, 4, 5, 6, 6, 5, 7, 0, 4, 2, 2, 4, 6, 1, 3, 5, 5, 3, 7, 0, 1, 4, 4, 1, 5,
        2, 6, 3, 3, 6, 7,
    ]);
    let metres = |v: Um| v.0 as f64 / 1e6;
    let nodes:Vec<_>=a.parts.iter().map(|b|json!({"mesh":0,"name":b.name,"translation":b.origin.map(metres),"scale":b.size.map(metres)})).collect();
    let [r, g, b] = a.stock.color;
    let root: gltf_json::Root = serde_json::from_value(json!({
    "asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":(0..nodes.len()).collect::<Vec<_>>()}],"nodes":nodes,
    "buffers":[{"byteLength":bytes.len(),"uri":format!("data:application/octet-stream;base64,{}",BASE64_STANDARD.encode(bytes))}],
    "bufferViews":[{"buffer":0,"byteLength":96,"target":34962},{"buffer":0,"byteOffset":96,"byteLength":36,"target":34963}],
    "accessors":[{"bufferView":0,"componentType":5126,"count":8,"type":"VEC3","min":[0,0,0],"max":[1,1,1]},{"bufferView":1,"componentType":5121,"count":36,"type":"SCALAR"}],
    "materials":[{"pbrMetallicRoughness":{"baseColorFactor":[r,g,b,1.0],"metallicFactor":0.0,"roughnessFactor":a.stock.roughness}}],
    "meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1,"material":0}]}]
    }))?;
    Ok(serde_json::to_vec_pretty(&root)?)
}
