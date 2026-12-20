use assembly::Graph;
use model::*;
pub struct Manual {
    pub tools: Vec<&'static str>,
    pub steps: Vec<String>,
}
pub fn generate(parts: &[Panel], graph: &Graph) -> Manual {
    let mut tools = vec!["Tape", "Square", "Clamps", "Panel saw"];
    if graph.steps.iter().any(|s| s.screws() > 0) {
        tools.extend(["Drill", "Countersink", "Driver"])
    }
    let steps = graph
        .steps
        .iter()
        .map(|s| {
            let p = &parts[s.part];
            if let Some(f) = &s.fittings {
                return format!(
                    "{} - Fit {} {:?} hinges to {} with 3 mm gaps. Fit pull and test swing.",
                    p.name,
                    f.stations.len(),
                    f.hand,
                    parts[f.support].name
                );
            }
            let action = match p.role {
                Role::Shelf | Role::Divider => {
                    return format!(
                        "{} - Slide in from front. Fit {} brackets per schedule.",
                        p.name,
                        s.connections.len() * 2
                    );
                }
                Role::Front { .. } | Role::Door { .. } => "Fit hinges.",
                Role::Bottom => "Mark front and left. Support level with underside accessible.",
                Role::Upright => "Clamp square, flush at front. Drive from below into lower edge.",
                Role::Top => "Align flush with sides and front. Drive down into upright edges.",
                Role::Back => "Square case. Align to back schedule. Screw to vertical edges.",
            };
            format!("{} - {action} ({} screws)", p.name, s.screws())
        })
        .collect();
    Manual { tools, steps }
}
