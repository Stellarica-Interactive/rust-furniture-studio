use std::{hint::black_box, time::Instant};
fn main() {
    for bays in [1, 3, 6] {
        let p = model::Project {
            bays,
            ..Default::default()
        };
        let run = || black_box(manufacturing::plan(black_box(&p)).unwrap());
        run();
        let start = Instant::now();
        for _ in 0..100 {
            run();
        }
        println!("{bays} bays: {:?} per plan", start.elapsed() / 100);
    }
}
