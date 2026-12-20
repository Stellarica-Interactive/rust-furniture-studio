//! A pivot node carries each front, its movable hinge leaves, pull and brass strips.
//! Fixed hinge leaves remain children of the scene. Units are metres.
use super::*;
use base64::prelude::*;
use serde_json::{Value, json};

fn push(nodes: &mut Vec<Value>, node: Value) -> usize {
    let id = nodes.len();
    nodes.push(node);
    id
}
fn metal(position: [f64; 3], scale: [f64; 3]) -> Value {
    json!({"mesh":1,"translation":position,"scale":scale})
}
pub(super) fn encode(a: &Plan, mut bytes: Vec<u8>, m: fn(Um) -> f64) -> Result<Vec<u8>> {
    let mut nodes = vec![];
    let mut roots = vec![];
    let mut channels = vec![];
    let mut screw_id = 0;
    let mut samplers = vec![];
    let mut views = vec![
        json!({"buffer":0,"byteLength":96,"target":34962}),
        json!({"buffer":0,"byteOffset":96,"byteLength":36,"target":34963}),
    ];
    let mut accessors = vec![
        json!({"bufferView":0,"componentType":5126,"count":8,"type":"VEC3","min":[0,0,0],"max":[1,1,1]}),
        json!({"bufferView":1,"componentType":5121,"count":36,"type":"SCALAR"}),
    ];
    let times = [0f32, 0.2, 0.5, 0.8, 1., 1.4, 1.6, 1.9, 2.2, 2.4];
    if a.kits > 0 {
        views.push(json!({"buffer":0,"byteOffset":bytes.len(),"byteLength":times.len()*4}));
        accessors.push(json!({"bufferView":2,"componentType":5126,"count":times.len(),"type":"SCALAR","min":[0],"max":[2.4]}));
        for t in times {
            bytes.extend_from_slice(&t.to_le_bytes());
        }
    }
    for s in &a.graph.steps {
        let b = &a.parts[s.part];
        for joint in &s.joints {
            let board = &a.parts[joint.through];
            for centre in joint.head_centres(board) {
                screw_id += 1;
                let position = std::array::from_fn(|i| m(board.origin[i] + centre[i]));
                roots.push(push(
                    &mut nodes,
                    fasteners::screw(
                        format!("Case screw {screw_id} - {}", board.name),
                        position,
                        joint.face.normal(),
                        m(manufacturing::HEAD_RADIUS),
                    ),
                ));
            }
        }
        let [x, y, z] = b.origin.map(m);
        let [w, h, d] = b.size.map(m);
        let stock = a.stock_ids[s.part];
        let mesh = if stock == 0 {
            0
        } else {
            (if a.kits > 0 { 10 } else { 3 }) + stock - 1
        };
        let mut panel = json!({"mesh":mesh,"name":b.name,"translation":[x,y,z],"scale":[w,h,d]});
        let Some(f) = &s.fittings else {
            roots.push(push(&mut nodes, panel));
            continue;
        };
        let px = m(f.pivot_x);
        let dx = x - px;
        panel["translation"] = json!([dx, 0., -d - 0.002]);
        let mut children = vec![push(&mut nodes, panel)];
        let left = f.hand == Hand::Left;
        for &station in &f.stations {
            let sy = m(station) - 0.015;
            let sign = if left { 1. } else { -1. };
            roots.push(push(
                &mut nodes,
                json!({"name":"Hinge pin","mesh":3,"translation":[px,y+m(station),z+d+0.002]}),
            ));
            for dy in manufacturing::PLATE_OFFSETS {
                let level = m(station + dy);
                let radius = m(manufacturing::PLATE_RADIUS);
                roots.push(push(
                    &mut nodes,
                    fasteners::screw(
                        "Fixed hinge screw".into(),
                        [px - sign * 0.006, y + level, z + d + 0.004],
                        [0, 0, 1],
                        radius,
                    ),
                ));
                children.push(push(
                    &mut nodes,
                    fasteners::screw(
                        "Moving hinge screw".into(),
                        [sign * 0.009, level, 0.002],
                        [0, 0, 1],
                        radius,
                    ),
                ));
            }
            roots.push(push(
                &mut nodes,
                metal(
                    [px + if left { -0.013 } else { -0.001 }, y + sy, z + d],
                    [0.014, 0.03, 0.004],
                ),
            ));
            children.push(push(
                &mut nodes,
                metal(
                    [if left { 0. } else { -0.018 }, sy, -0.002],
                    [0.018, 0.03, 0.004],
                ),
            ));
        }
        for piece in &f.pull.pieces {
            let [sx, sy, sz] = piece.size.map(m);
            let [u, v, r] = piece.centre.map(m);
            let translation = [dx + u - sx * 0.5, v - sy * 0.5, r - 0.002 - sz * 0.5];
            let mesh = 4 + 2 * f.pull.handle.finish.index() + usize::from(piece.round);
            children.push(push(&mut nodes,json!({"name":f.pull.handle.description(),"mesh":mesh,"translation":translation,"scale":[sx,sy,sz]})));
        }
        for &[u, v] in &f.pull.holes {
            children.push(push(
                &mut nodes,
                fasteners::screw(
                    "Pull screw".into(),
                    [dx + m(u), m(v), -d - 0.002],
                    [0, 0, -1],
                    m(manufacturing::HEAD_RADIUS),
                ),
            ));
        }
        for [x1, y1, x2, y2] in a.project.ornament.lines() {
            let u = w * f64::from(x2 - x1) / 1000.;
            let v = h * f64::from(y2 - y1) / 1000.;
            let theta = v.atan2(u);
            let mut strip = metal(
                [
                    dx + w * f64::from(x1) / 1000. + 0.0015 * theta.sin(),
                    h * f64::from(y1) / 1000. - 0.0015 * theta.cos(),
                    -0.002,
                ],
                [u.hypot(v), 0.003, 0.0004],
            );
            strip["rotation"] = json!([0., 0., (theta / 2.).sin(), (theta / 2.).cos()]);
            children.push(push(&mut nodes, strip));
        }
        let pivot = push(
            &mut nodes,
            json!({"name":format!("{} pivot",b.name),"translation":[px,y,z+d+0.002],"children":children}),
        );
        roots.push(pivot);
        let view = views.len();
        views.push(json!({"buffer":0,"byteOffset":bytes.len(),"byteLength":times.len()*16}));
        accessors.push(
            json!({"bufferView":view,"componentType":5126,"count":times.len(),"type":"VEC4"}),
        );
        for fraction in [0f32, 0.1, 0.5, 0.9, 1., 1., 0.9, 0.5, 0.1, 0.] {
            let t = fraction
                * f32::from(a.swing_limit).to_radians()
                * 0.5
                * if left { -1. } else { 1. };
            for value in [0., t.sin(), 0., t.cos()] {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        channels.push(json!({"sampler":samplers.len(),"target":{"node":pivot,"path":"rotation"}}));
        samplers.push(json!({"input":2,"output":view,"interpolation":"LINEAR"}));
    }
    let mut meshes = fasteners::meshes(&mut bytes, &mut views, &mut accessors, a.kits > 0);
    let material = |id: usize| {
        let stock = &a.quote.items[id].stock;
        let [r, g, b] = stock.color;
        json!({"name":stock.description,"pbrMetallicRoughness":{"baseColorFactor":[r,g,b,1.0],"metallicFactor":0.0,"roughnessFactor":stock.roughness}})
    };
    for i in 1..a.quote.items.len() {
        let mut mesh = meshes[0].clone();
        mesh["primitives"][0]["material"] = json!(5 + i);
        meshes.push(mesh);
    }
    let animations = if channels.is_empty() {
        vec![]
    } else {
        vec![json!({"name":"Open and close","channels":channels,"samplers":samplers})]
    };
    let mut root = json!({
    "asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":roots}],"nodes":nodes,"animations":animations,
    "buffers":[{"byteLength":bytes.len(),"uri":format!("data:application/octet-stream;base64,{}",BASE64_STANDARD.encode(bytes))}],
    "bufferViews":views,"accessors":accessors,
    "materials":[material(0),
    {"pbrMetallicRoughness":{"baseColorFactor":[1.,0.59,0.13,1.],"metallicFactor":0.7,"roughnessFactor":0.3}},
    {"name":"Steel","pbrMetallicRoughness":{"baseColorFactor":[0.56,0.61,0.65,1.],"metallicFactor":0.82,"roughnessFactor":0.32}},
    {"name":"Drive recess","pbrMetallicRoughness":{"baseColorFactor":[0.02,0.02,0.02,1.],"metallicFactor":0.2,"roughnessFactor":0.6}},
    {"name":"Nickel","pbrMetallicRoughness":{"baseColorFactor":[0.72,0.73,0.71,1.],"metallicFactor":0.82,"roughnessFactor":0.3}},
    {"name":"Black","pbrMetallicRoughness":{"baseColorFactor":[0.035,0.035,0.035,1.],"metallicFactor":0.45,"roughnessFactor":0.42}}],
    "meshes":meshes
    });
    root["materials"]
        .as_array_mut()
        .unwrap()
        .extend((1..a.quote.items.len()).map(material));
    let root: gltf_json::Root = serde_json::from_value(root)?;
    Ok(serde_json::to_vec_pretty(&root)?)
}
