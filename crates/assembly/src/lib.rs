//! Edges include precedence and clearance of each panel's insertion path.
use joinery::{Face, Joint};
use model::*;
#[derive(Debug)]
pub struct Step {
    pub part: usize,
    pub fittings: Option<joinery::Fittings>,
    pub joints: Vec<Joint>,
    pub connections: Vec<joinery::Connection>,
    pub offset: [i32; 3],
}
impl Step {
    pub fn screws(&self) -> usize {
        self.joints.iter().map(|j| j.holes.len()).sum()
    }
}
pub struct Graph {
    pub requires: Vec<Vec<usize>>,
    pub steps: Vec<Step>,
}
pub fn order(edges: &[Vec<usize>]) -> Result<Vec<usize>, String> {
    let mut sorted = Vec::new();
    if edges.iter().flatten().any(|&i| i >= edges.len()) {
        return Err("Unknown prerequisite".into());
    }
    while sorted.len() < edges.len() {
        let next = (0..edges.len())
            .find(|i| !sorted.contains(i) && edges[*i].iter().all(|d| sorted.contains(d)))
            .ok_or("Cyclic assembly dependencies")?;
        sorted.push(next)
    }
    Ok(sorted)
}
pub fn build(parts: &[Panel], joints: Vec<Joint>) -> Result<Graph, String> {
    let mut requires = vec![vec![]; parts.len()];
    let mut ops = vec![vec![]; parts.len()];
    for j in joints {
        if j.through >= parts.len() || j.into >= parts.len() {
            return Err("Joint references missing panel".into());
        }
        let (a, b) = if matches!(j.face, Face::Underside) {
            (j.through, j.into)
        } else {
            (j.into, j.through)
        };
        requires[b].push(a);
        ops[b].push(j)
    }
    let mut directions = vec![];
    for (i, p) in parts.iter().enumerate() {
        let offset = match p.role {
            Role::Bottom => [0, -1, 0],
            Role::Back => [0, 0, -1],
            Role::Shelf | Role::Divider => {
                requires[i].extend(parts.iter().enumerate().filter_map(|(id, b)| {
                    matches!(b.role, Role::Top | Role::Bottom | Role::Upright).then_some(id)
                }));
                [0, 0, 1]
            }
            Role::Front { .. } | Role::Door { .. } => {
                let hardware = joinery::fittings(p).ok_or("Missing door hardware")?;
                if !matches!(
                    parts.get(hardware.support).map(|p| p.role),
                    Some(Role::Upright | Role::Divider)
                ) {
                    return Err("Missing hinge support".into());
                }
                requires[i].push(hardware.support);
                for (id, b) in parts.iter().enumerate() {
                    if b.role == Role::Back {
                        requires[i].push(id)
                    }
                }
                [0, 0, 1]
            }
            _ => [0, 1, 0],
        };
        directions.push(offset);
        for (k, q) in parts.iter().enumerate() {
            if i == k {
                continue;
            }
            if p.role == Role::Back && matches!(q.role, Role::Top | Role::Shelf | Role::Divider) {
                requires[i].push(k)
            }
            // A blocker on the outward ray must be installed later. Touching edges slide freely.
            let axis = if offset[2] != 0 { 2 } else { 1 };
            if (0..3).filter(|&a| a != axis).all(|a| {
                p.origin[a] < q.origin[a] + q.size[a] && q.origin[a] < p.origin[a] + p.size[a]
            }) {
                if p.origin[axis] < q.origin[axis] + q.size[axis]
                    && q.origin[axis] < p.origin[axis] + p.size[axis]
                {
                    return Err(format!("{} overlaps {}", p.name, q.name));
                }
                if (q.origin[axis] > p.origin[axis]) == (offset[axis] > 0)
                    && !requires[k].contains(&i)
                {
                    requires[k].push(i)
                }
            }
        }
    }
    let sequence = order(&requires)?;
    let mut fixings = vec![vec![]; parts.len()];
    let mut rank = vec![0; parts.len()];
    for (n, &id) in sequence.iter().enumerate() {
        rank[id] = n;
    }
    for c in joinery::connections(parts)? {
        let last = if rank[c.panel] > rank[c.support] {
            c.panel
        } else {
            c.support
        };
        fixings[last].push(c);
    }
    // Stagger face hinges on shared dividers, including mismatched leaf heights.
    // Keep at least 32 mm between centres for the 30 mm plates.
    let mut occupied = vec![Vec::<Um>::new(); parts.len()];
    let mut hardware = vec![None; parts.len()];
    for &part in &sequence {
        if let Some(mut f) = joinery::fittings(&parts[part]) {
            let b = &parts[part];
            let used = &mut occupied[f.support];
            let mut last = mm(-12);
            for station in &mut f.stations {
                let target = *station;
                let location = (0..=120)
                    .flat_map(|d| [target + mm(d), target - mm(d)])
                    .find(|&v| {
                        v >= last + mm(32)
                            && v <= b.size[1] - mm(20)
                            && used
                                .iter()
                                .all(|u| ((b.origin[1] + v).0 - u.0).abs() >= 32000)
                    })
                    .ok_or_else(|| {
                        format!(
                            "Hinge conflict at {}. Change hinge side or resize the opening.",
                            b.name
                        )
                    })?;
                *station = location;
                last = location;
                used.push(b.origin[1] + location);
            }
            hardware[part] = Some(f);
        }
    }
    let steps = sequence
        .into_iter()
        .map(|part| Step {
            part,
            connections: std::mem::take(&mut fixings[part]),
            fittings: hardware[part].take(),
            joints: std::mem::take(&mut ops[part]),
            offset: directions[part],
        })
        .collect();
    Ok(Graph { requires, steps })
}
#[test]
fn cycles() {
    assert!(order(&[vec![1], vec![0]]).is_err());
    assert!(order(&[vec![2]]).is_err());
    assert_eq!(order(&[vec![1], vec![]]).unwrap(), [1, 0])
}

#[test]
fn detect_blocked_path_and_overlapping_solids() {
    let a = Panel {
        name: "Lower".into(),
        role: Role::Upright,
        origin: [mm(0); 3],
        size: [mm(20); 3],
    };
    let mut b = Panel {
        name: "Upper".into(),
        ..a.clone()
    };
    assert!(build(&[a.clone(), b.clone()], vec![]).is_err());
    b.origin[1] = mm(40);
    let g = build(&[b, a], vec![]).unwrap();
    assert_eq!(g.steps[0].part, 1);
    assert_eq!(g.requires[0], [1]);
}
