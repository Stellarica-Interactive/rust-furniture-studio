//! Shared local meshes. Screw faces point along +Z and scale by head radius.
//! The cross is recessed into the metal with a shallow lip above the surface.
use serde_json::{Value, json};
use std::f32::consts::TAU;

type Point = [f32; 3];
fn quad(out: &mut Vec<Point>, a: Point, b: Point, c: Point, d: Point) {
    out.extend([a, b, c, a, c, d]);
}

fn head() -> [Vec<Point>; 2] {
    let mut rim = vec![];
    let mut drive = vec![];
    // Radial distance to the edge of two overlapping rectangular slots.
    let section = |i: usize| {
        let (y, x) = (TAU * i as f32 / 64.).sin_cos();
        let wide = x.abs().max(y.abs());
        let narrow = x.abs().min(y.abs());
        let slot = (0.55 / wide).min(0.115 / narrow.max(1e-6));
        let pt = |r: f32, z| [x * r, y * r, z];
        [
            pt(slot * 0.8, 0.008),
            pt(slot, 0.06),
            pt(0.84, 0.06),
            pt(1., 0.008),
            pt(1., -0.01),
        ]
    };
    for i in 0..64 {
        let a = section(i);
        let b = section(i + 1);
        drive.extend([[0., 0., 0.008], a[0], b[0]]);
        quad(&mut drive, a[0], a[1], b[1], b[0]);
        for j in 1..4 {
            quad(&mut rim, a[j], a[j + 1], b[j + 1], b[j]);
        }
    }
    [rim, drive]
}

fn pin() -> Vec<Point> {
    let mut out = vec![];
    for (low, high) in [(-0.0155, -0.00515), (-0.00485, 0.00485), (0.00515, 0.0155)] {
        for i in 0..32 {
            let pt = |k: usize, y: f32| {
                let (s, c) = (TAU * k as f32 / 32.).sin_cos();
                [c * 0.00245, y, s * 0.00245]
            };
            let (a, b, c, d) = (pt(i, low), pt(i, high), pt(i + 1, high), pt(i + 1, low));
            quad(&mut out, a, b, c, d);
            out.extend([[0., low, 0.], a, d, [0., high, 0.], c, b]);
        }
    }
    out
}

fn knob() -> Vec<Point> {
    let mut out = vec![];
    for i in 0..40 {
        let pt = |k: usize, z| {
            let (s, c) = (TAU * k as f32 / 40.).sin_cos();
            [0.5 + 0.5 * c, 0.5 + 0.5 * s, z]
        };
        let (a, b, c, d) = (pt(i, 0.), pt(i + 1, 0.), pt(i + 1, 1.), pt(i, 1.));
        quad(&mut out, a, b, c, d);
        out.extend([[0.5, 0.5, 0.], b, a, [0.5, 0.5, 1.], d, c]);
    }
    out
}

pub fn meshes(
    bytes: &mut Vec<u8>,
    views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    with_pin: bool,
) -> Vec<Value> {
    let mut primitive = |vertices: Vec<Point>, material: usize| {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        let offset = bytes.len();
        for point in &vertices {
            for i in 0..3 {
                min[i] = min[i].min(point[i]);
                max[i] = max[i].max(point[i]);
                bytes.extend_from_slice(&point[i].to_le_bytes());
            }
        }
        let view = views.len();
        let accessor = accessors.len();
        views.push(
            json!({"buffer":0,"byteOffset":offset,"byteLength":bytes.len()-offset,"target":34962}),
        );
        accessors.push(json!({"bufferView":view,"componentType":5126,"count":vertices.len(),"type":"VEC3","min":min,"max":max}));
        json!({"attributes":{"POSITION":accessor},"material":material})
    };
    let [rim, drive] = head();
    let mut meshes = vec![
        json!({"primitives":[{"attributes":{"POSITION":0},"indices":1,"material":0}]}),
        json!({"primitives":[{"attributes":{"POSITION":0},"indices":1,"material":1}]}),
        json!({"name":"Cross drive","primitives":[primitive(rim,2),primitive(drive,3)]}),
    ];
    if with_pin {
        meshes.push(json!({"name":"Hinge pin","primitives":[primitive(pin(),1)]}));
        // Box and cylinder reuse the same vertex buffers for each metal.
        let round = primitive(knob(), 1);
        for mat in [1, 4, 5] {
            meshes.push(
                json!({"primitives":[{"attributes":{"POSITION":0},"indices":1,"material":mat}]}),
            );
            let mut part = round.clone();
            part["material"] = json!(mat);
            meshes.push(json!({"primitives":[part]}));
        }
    }
    meshes
}

pub fn screw(name: String, position: [f64; 3], normal: [i8; 3], radius: f64) -> Value {
    let q = std::f64::consts::FRAC_1_SQRT_2;
    let rotation = match normal {
        [0, 1, 0] => [-q, 0., 0., q],
        [0, -1, 0] => [q, 0., 0., q],
        [0, 0, -1] => [0., 1., 0., 0.],
        _ => [0., 0., 0., 1.],
    };
    json!({"name":name,"mesh":2,"translation":position,"rotation":rotation,"scale":[radius,radius,radius]})
}
