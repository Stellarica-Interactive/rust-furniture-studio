use model::*;
pub fn solve(p: &Project) -> Result<Vec<Panel>, String> {
    materials::stock(p)?;
    if p.version != 1 {
        return Err("Unsupported project version".into());
    }
    if let Some(layout) = &p.cabinet {
        return cabinet::solve(p, layout);
    }
    if !(1..=6).contains(&p.bays)
        || !(mm(400)..=mm(3000)).contains(&p.width)
        || !(mm(250)..=mm(900)).contains(&p.height)
        || !(mm(240)..=mm(800)).contains(&p.depth)
    {
        return Err("Use 1–6 bays, width 400–3000, height 250–900 and depth 240–800 mm".into());
    }
    let (w, h, d, t) = (p.width, p.height, p.depth, p.thickness);
    let n = i64::from(p.bays);
    if w.0 - (n + 1) * t.0 < n * 120000 {
        return Err("Each opening needs at least 120 mm clear width".into());
    }
    let zero = mm(0);
    let mut parts = vec![Panel {
        name: "Base".into(),
        role: Role::Bottom,
        origin: [zero, zero, t],
        size: [w, t, d - t],
    }];
    // Divide the complete pitch before rounding. The last upright always ends flush.
    for i in 0..=n {
        parts.push(Panel {
            name: if i == 0 {
                "Left".into()
            } else if i == n {
                "Right".into()
            } else {
                format!("Divider {i}")
            },
            role: Role::Upright,
            origin: [Um((w - t).0 * i / n), t, t],
            size: [t, h - t - t, d - t],
        });
    }
    parts.push(Panel {
        name: "Top".into(),
        role: Role::Top,
        origin: [zero, h - t, t],
        size: [w, t, d - t],
    });
    parts.push(Panel {
        name: "Back".into(),
        role: Role::Back,
        origin: [zero; 3],
        size: [w, h, t],
    });
    for (bay, door) in p.doors.iter().take(p.bays as usize).enumerate() {
        if let Some(hand) = *door {
            let x = parts[bay + 1].origin[0] + t + REVEAL;
            let width = parts[bay + 2].origin[0] - REVEAL - x;
            parts.push(Panel {
                name: format!("Door {}", bay + 1),
                role: Role::Door { bay, hand },
                origin: [x, t + REVEAL, d - t],
                size: [width, h - t - t - REVEAL - REVEAL, t],
            });
        }
    }
    Ok(parts)
}
mod cabinet;
