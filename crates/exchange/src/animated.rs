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
        let [x, y, z] = b.origin.map(m);
        let [w, h, d] = b.size.map(m);
        let mut panel = json!({"mesh":0,"name":b.name,"translation":[x,y,z],"scale":[w,h,d]});
        let Some(f) = &s.fittings else {
            roots.push(push(&mut nodes, panel));
            continue;
        };
        let px = m(f.pivot_x);
        let dx = x - px;
        panel["translation"] = json!([dx, 0., -d - 0.002]);
        let mut children = vec![push(&mut nodes, panel)];
        let left = f.hand == Hand::Left;
        for station in f.stations {
            let sy = m(station) - 0.015;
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
        children.push(push(
            &mut nodes,
            metal(
                [dx + m(f.pull[0]) - 0.008, m(f.pull[1]) - 0.008, -0.002],
                [0.016, 0.016, 0.010],
            ),
        ));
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
            let t = fraction * std::f32::consts::FRAC_PI_4 * if left { -1. } else { 1. };
            for value in [0., t.sin(), 0., t.cos()] {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        channels.push(json!({"sampler":samplers.len(),"target":{"node":pivot,"path":"rotation"}}));
        samplers.push(json!({"input":2,"output":view,"interpolation":"LINEAR"}));
    }
    let [r, g, b] = a.stock.color;
    let animations = if channels.is_empty() {
        vec![]
    } else {
        vec![json!({"name":"Open and close","channels":channels,"samplers":samplers})]
    };
    let root: gltf_json::Root = serde_json::from_value(json!({
    "asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":roots}],"nodes":nodes,"animations":animations,
    "buffers":[{"byteLength":bytes.len(),"uri":format!("data:application/octet-stream;base64,{}",BASE64_STANDARD.encode(bytes))}],
    "bufferViews":views,"accessors":accessors,
    "materials":[{"pbrMetallicRoughness":{"baseColorFactor":[r,g,b,1.0],"metallicFactor":0.0,"roughnessFactor":a.stock.roughness}},
    {"pbrMetallicRoughness":{"baseColorFactor":[1.,0.59,0.13,1.],"metallicFactor":0.7,"roughnessFactor":0.3}}],
    "meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1,"material":0}]},{"primitives":[{"attributes":{"POSITION":0},"indices":1,"material":1}]}]
    }))?;
    Ok(serde_json::to_vec_pretty(&root)?)
}
