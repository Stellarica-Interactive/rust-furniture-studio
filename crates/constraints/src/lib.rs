use model::*;
pub fn solve(p: &Project) -> Result<Vec<Panel>, String> {
    materials::validate(p)?;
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
    let (w, h, d) = (p.width, p.height, p.depth);
    let [x_axis, y_axis] = p.axes();
    let base = p.gauge(Group::Base);
    let top = p.gauge(Group::Top);
    let back = p.gauge(Group::Back);
    let door_t = p.gauge(Group::Doors);
    let side = p.gauge(Group::Case);
    let divider = x_axis.inner;
    let clear = y_axis.start(GRID) - base;
    let n = i64::from(p.bays);
    if w.0 - 2 * side.0 - (n - 1) * divider.0 < n * 120000 {
        return Err("Each opening needs at least 120 mm clear width".into());
    }
    let zero = mm(0);
    let mut parts = vec![Panel {
        name: "Base".into(),
        role: Role::Bottom,
        origin: [zero, zero, back],
        size: [w, base, d - back],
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
            origin: [
                if i == 0 {
                    zero
                } else {
                    side - divider + Um(x_axis.pitch().0 * i / n)
                },
                base,
                back,
            ],
            size: [
                if i == 0 || i == n { side } else { divider },
                clear,
                d - back,
            ],
        });
    }
    parts.push(Panel {
        name: "Top".into(),
        role: Role::Top,
        origin: [zero, h - top, back],
        size: [w, top, d - back],
    });
    parts.push(Panel {
        name: "Back".into(),
        role: Role::Back,
        origin: [zero; 3],
        size: [w, h, back],
    });
    for (bay, door) in p.doors.iter().take(p.bays as usize).enumerate() {
        if let Some(hand) = *door {
            let x = parts[bay + 1].origin[0] + parts[bay + 1].size[0] + REVEAL;
            let width = parts[bay + 2].origin[0] - REVEAL - x;
            if !swing_fits(width, door_t, REVEAL) {
                return Err(format!("Door {} needs more swing clearance", bay + 1));
            }
            parts.push(Panel {
                name: format!("Door {}", bay + 1),
                role: Role::Door { bay, hand },
                origin: [x, base + REVEAL, d - door_t],
                size: [width, clear - REVEAL - REVEAL, door_t],
            });
        }
    }
    Ok(parts)
}
// Rear free corner swept about the face hinge, evaluated in integer micrometres.
fn swing_fits(width: Um, t: Um, gap: Um) -> bool {
    let r = width.0 + REVEAL.0 / 2;
    r.pow(2) + (t.0 + 2000).pow(2) <= (r + gap.0).pow(2)
}
mod cabinet;
