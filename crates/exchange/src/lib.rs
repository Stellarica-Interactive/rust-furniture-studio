//! Project and shop packet I/O. Export into a new directory to avoid overwriting jobs.
use manufacturing::{FASTENER, Plan};
use model::*;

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
    let mut cuts =
        String::from("panel,grain_mm,cross_mm,thickness_mm,sheet,x_mm,y_mm,stock_id,material\n");
    let mut drill = String::from(
        "step,through,into,face,x_from_cabinet_left_mm,from_front_or_back_panel_bottom_mm\n",
    );
    let mut pages = vec![];
    let mut diagrams = vec![];
    let mut first = vec![
        format!(
            "{}   /   {} x {} x {} mm   (W x H x D)",
            p.title(),
            p.width,
            p.height,
            p.depth
        ),
        format!(
            "{} planning sheets   /   {} x {}   /   kerf {}",
            a.layout.sheets, p.sheet[0], p.sheet[1], p.kerf
        ),
        format!("{} x {}", a.screws, FASTENER),
        format!("Tools: {}", a.manual.tools.join(", ")),
        "Cut schedule    /    grain x cross in mm    /    X,Y from sheet top left".into(),
    ];
    let mut order = String::new();
    let mut request = String::from(
        "\u{feff}Fornecedor;Material;Espessura_mm;Orla;Comprimento_mm;Largura_mm;Quantidade;Pecas;EUR_m2_IVA;Produto\n",
    );
    for (id, it) in a.quote.items.iter().enumerate() {
        let stock = &it.stock;
        let board = stock.board;
        let source = it.source(p);
        let url = stock.vendor.url(board.thickness);
        let rate = stock
            .rate
            .map(|r| format!("{},{:02}", r / 100, r % 100))
            .unwrap_or_default();
        let name = manufacturing::materials::sample(board.decor)
            .map_or_else(|| format!("{:?} plywood", p.finish), |s| s.name.to_owned());
        let edge = if board.edged { "4 lados" } else { "Sem orla" };
        let mut groups = std::collections::BTreeMap::new();
        for (i, b) in a
            .parts
            .iter()
            .enumerate()
            .filter(|(i, _)| a.stock_ids[*i] == id)
        {
            groups
                .entry(b.blank())
                .or_insert_with(Vec::new)
                .push(&a.parts[i].name[..]);
        }
        let decimal = |t: Um| t.to_string().replace('.', ",");
        for ([w, h], names) in groups {
            request.push_str(&format!(
                "\"{}\";{name};{};{edge};{};{};{};{};{rate};{url}\n",
                source.replace('"', "\"\""),
                decimal(board.thickness),
                decimal(w),
                decimal(h),
                names.len(),
                names.join(" + ")
            ));
        }
        let label = format!("M{}  {} / {}", id + 1, source, stock.description);
        first.push(label.clone());
        let basis = if url.is_empty() {
            format!(
                "{} sheets / {}",
                it.sheets,
                if board.thickness == p.thickness {
                    format!("{} @ {} cents", p.sku, p.sheet_cents)
                } else {
                    "custom plywood".into()
                }
            )
        } else {
            format!(
                "{:.4} m²  {}\n{}",
                it.area_um2 as f64 / 1e12,
                if rate.is_empty() {
                    String::new()
                } else {
                    format!("@ {rate} EUR/m² IVA incl.")
                },
                url
            )
        };
        order.push_str(&format!("{label}   {}\n{basis}\n", it.price()));
    }
    fs::write(dir.join("pedido-pt.csv"), request)?;
    for note in &a.quote.notes {
        first.push(note.clone());
        order.push_str(&format!("{note}\n"));
    }
    let total = if a.quote.pending {
        "Priced subtotal (quotes pending)"
    } else {
        "Estimated total"
    };
    for v in &a.layout.placements {
        let b = &a.parts[v.part];
        let [w, h] = b.blank();
        cuts.push_str(&format!(
            "{},{w},{h},{},{},{},{},M{},{}\n",
            b.name,
            a.stock(v.part).board.thickness,
            v.sheet + 1,
            v.x,
            v.y,
            a.stock_ids[v.part] + 1,
            a.stock(v.part).description
        ));
        first.push(format!(
            "Sheet {}    {:12}   {w} x {h}    at {}, {}    M{}    {} mm",
            v.sheet + 1,
            b.name,
            v.x,
            v.y,
            a.stock_ids[v.part] + 1,
            a.stock(v.part).board.thickness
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
    if let Some(c) = &p.cabinet {
        first.push(format!(
            "{} angle brackets including fixings. See connection and placement schedules.",
            a.brackets
        ));
        first.push(format!(
            "{} hinges, {} pulls. Kit price includes all hinges for each leaf.",
            a.hinges, a.kits
        ));
        first.push(
            "Verify anchorage, wall support and door ratings with your installer before use."
                .into(),
        );
        let mut positions =
            String::from("panel,x_left_mm,y_bottom_mm,z_rear_mm,width_mm,height_mm,depth_mm\n");
        let mut joints = String::from("step,panel,end,support,from_panel_front_mm\n");
        let mut schedule = vec![format!(
            "Panel origins   /   {} openings   /   mm from cabinet left, bottom, rear",
            c.cells.len()
        )];
        for b in &a.parts {
            let [x, y, z] = b.origin;
            let [w, h, d] = b.size;
            positions.push_str(&format!("{},{x},{y},{z},{w},{h},{d}\n", b.name));
            schedule.push(format!("{}    X {x}    Y {y}    Z {z}", b.name));
        }
        schedule.push("Angle brackets   /   offsets from board front. Transfer fixing holes from actual bracket.".into());
        for (i, s) in a.graph.steps.iter().enumerate() {
            for link in &s.connections {
                let (b, support) = (&a.parts[link.panel].name, &a.parts[link.support].name);
                let [lo, hi] = link.offsets;
                for at in link.offsets {
                    joints.push_str(&format!("{},{b},{},{support},{at}\n", i + 1, link.end));
                }
                schedule.push(format!(
                    "Step {}    {b} {} to {support}    {lo}, {hi} mm",
                    i + 1,
                    link.end
                ));
            }
        }
        fs::write(dir.join("placements.csv"), positions)?;
        fs::write(dir.join("brackets.csv"), joints)?;
        first.extend(schedule);
    }
    pages.extend(first.chunks(48).map(|p| p.to_vec()));
    diagrams.resize(pages.len(), None);
    for (i, s) in a.graph.steps.iter().enumerate() {
        if s.joints.is_empty() {
            continue;
        }
        let mut lines = vec![
            format!("Step {}    /    {}", i + 1, a.manual.steps[i]),
            "All dimensions in mm. X always measured from the cabinet's left as seen from FRONT.".into(),
            "On rear face measure up from that panel bottom. On top and underside measure back from front.".into(),
        ];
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
        for chunk in lines.chunks(40) {
            diagrams.push((lines.len() <= 40).then_some(i));
            pages.push(chunk.to_vec());
        }
    }
    if a.kits > 0 {
        pages.extend(fronts(dir, a)?.chunks(48).map(|p| p.to_vec()));
    }
    fs::write(dir.join("cuts.csv"), cuts)?;
    fs::write(dir.join("drilling.csv"), drill)?;
    let mut handle_list = String::new();
    for step in &a.graph.steps {
        if let Some(f) = &step.fittings {
            handle_list.push_str(&format!(
                "{}  /  {}\n",
                a.parts[step.part].name,
                f.pull.handle.description()
            ));
        }
    }
    fs::write(
        dir.join("order.txt"),
        format!(
            "{order}\n{} planning sheets {} x {} mm\n{} x {} @ {} cents\n{} door kits ({} hinges in total, one pull per door and fixings) @ {} cents\n{} angle brackets with fixings @ {} cents\n{total} {} cents\n{handle_list}",
            a.layout.sheets,
            p.sheet[0],
            p.sheet[1],
            a.screws,
            FASTENER,
            p.screw_cents,
            a.kits,
            a.hinges,
            p.kit_cents,
            a.brackets,
            p.cabinet.as_ref().map_or(0, |c| c.bracket_cents),
            a.quote.cents
        ),
    )?;
    fs::write(dir.join("manual.pdf"), pdf(pages, a, &diagrams))?;
    fs::write(dir.join("stand.gltf"), gltf(a)?)?;
    for sheet in 0..a.layout.sheets {
        drawing(dir, a, sheet)?
    }
    Ok(())
}
fn pdf(pages: Vec<Vec<String>>, a: &Plan, diagrams: &[Option<usize>]) -> Vec<u8> {
    use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};
    let mut doc = Pdf::new();
    let tree = Ref::new(2);
    let font = Ref::new(3);
    doc.catalog(Ref::new(1)).pages(tree);
    doc.type1_font(font)
        .base_font(Name(b"Helvetica"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));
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
                .show(Str(&line
                    .chars()
                    .map(|c| u8::try_from(c).unwrap_or(b'?'))
                    .collect::<Vec<_>>()))
                .end_text();
        }
        // Every fastened step has a single through panel, with coordinates in the
        // marked cabinet frame. Do not mirror the rear when laying out the holes.
        if let Some(Some(id)) = diagrams.get(i)
            && let Some(step) = a.graph.steps.get(*id)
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
                "panel bottom"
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
                Text::new(format!(
                    "{l} x {d} · M{} · {} mm",
                    a.stock_ids[v.part] + 1,
                    a.stock(v.part).board.thickness
                ))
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
            e.common.layer = format!("M{}_{}", a.stock_ids[v.part] + 1, b.name.replace(' ', "_"));
            cad.add_entity(e);
        }
    }
    let file = dir.join(format!("sheet-{}", sheet + 1));
    svg::save(file.with_extension("svg"), &doc)?;
    cad.save_file(file.with_extension("dxf"))?;
    Ok(())
}
fn gltf(a: &Plan) -> Result<Vec<u8>> {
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
    animated::encode(a, bytes, metres)
}
mod animated;
mod fasteners;

fn fronts(dir: &Path, a: &Plan) -> Result<Vec<String>> {
    use svg::node::element::{Circle, Line};
    let mut csv = String::from(
        "panel,hand,support,axis_x_from_cabinet_left_mm,lower_from_door_bottom_mm,upper_from_door_bottom_mm,pull_x_from_door_left_mm,pull_y_from_door_bottom_mm,all_stations_mm,handle,bolt_centres_mm\n",
    );
    let mut page = vec![
        format!(
            "Door hardware   /   {} face hinges, {} pulls, matching fixings",
            a.hinges, a.kits
        ),
        format!(
            "Front finish: {:?}. Apply artwork before fitting hardware.",
            a.project.ornament
        ),
        "Use 3 mm spacers all around. Mark hinge centres up from each door bottom.".into(),
        "Axis midway across reveal, 2 mm forward of face. X from cabinet left as seen from front."
            .into(),
        "Use actual hinge and pull templates for pilot locations and depths. Use kit screws."
            .into(),
        format!(
            "Bolt X Y from door lower left in mm. Check {} degree swing before loading.",
            a.swing_limit
        ),
    ];
    let lines = a.project.ornament.lines();
    for step in &a.graph.steps {
        let Some(f) = &step.fittings else { continue };
        let b = &a.parts[step.part];
        let support = &a.parts[f.support].name;
        let lo = f.stations[0];
        let hi = f.stations[f.stations.len() - 1];
        let stations = f
            .stations
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" / ");
        let [x, y] = f.pull.centre;
        let bolts = f
            .pull
            .holes
            .iter()
            .map(|[u, v]| format!("{u} {v}"))
            .collect::<Vec<_>>()
            .join(" / ");
        let handle = f.pull.handle.description();
        csv.push_str(&format!(
            "{},{:?},{support},{},{lo},{hi},{x},{y},{stations},{handle},{bolts}\n",
            b.name, f.hand, f.pivot_x
        ));
        page.extend([
            String::new(),
            format!(
                "{}  /  {:?} on {support}  /  axis X {} mm",
                b.name, f.hand, f.pivot_x
            ),
            format!("Hinge heights {stations} mm. Pull centre {x}, {y} mm."),
            format!("{handle}   /   Bolts {bolts}"),
        ]);
        let [w, h, _] = b.size;
        let mut svg = svg::Document::new()
            .set("width", format!("{w}mm"))
            .set("height", format!("{h}mm"))
            .set("viewBox", format!("0 0 {w} {h}"));
        let at = |length: Um, t: i32| Um((length.0 * i64::from(t) + 500) / 1000).to_string();
        for (color, width) in [("#28190f", 5.6), ("#cc963c", 3.)] {
            for &[x1, y1, x2, y2] in &lines {
                svg = svg.add(
                    Line::new()
                        .set("x1", at(w, x1))
                        .set("x2", at(w, x2))
                        .set("y1", at(h, 1000 - y1))
                        .set("y2", at(h, 1000 - y2))
                        .set("stroke", color)
                        .set("stroke-width", width)
                        .set("stroke-linecap", "round"),
                );
            }
        }
        for (index, &[x, y]) in f.pull.holes.iter().enumerate() {
            svg = svg.add(
                Circle::new()
                    .set("id", format!("pull-centre-{}", index + 1))
                    .set("cx", x.to_string())
                    .set("cy", (h - y).to_string())
                    .set("r", 1)
                    .set("fill", "#bd2626"),
            );
        }
        svg::save(
            dir.join(format!("{}.svg", b.name.to_lowercase().replace(' ', "-"))),
            &svg,
        )?;
    }
    fs::write(dir.join("fittings.csv"), csv)?;
    Ok(page)
}
