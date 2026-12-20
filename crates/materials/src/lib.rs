use model::*;
pub struct Stock {
    pub description: String,
    pub color: [f32; 3],
    pub roughness: f32,
}
pub fn stock(p: &Project) -> Result<Stock, String> {
    if !(mm(15)..=mm(22)).contains(&p.thickness) || p.thickness.0 % 2 != 0 {
        return Err("Use 15–22 mm plywood in increments of 0.002 mm".into());
    }
    if p.sheet.iter().any(|v| !(mm(200)..=mm(6000)).contains(v))
        || !(mm(0)..=mm(10)).contains(&p.kerf)
    {
        return Err("Sheet sides must be 200–6000 mm and kerf 0–10 mm".into());
    }
    let (color, roughness) = match p.finish {
        Finish::Ivory => ([0.87, 0.82, 0.71], 0.72),
        Finish::Oak => ([0.64, 0.36, 0.15], 0.48),
        Finish::Walnut => ([0.22, 0.085, 0.04], 0.37),
        Finish::Birch => ([0.84, 0.67, 0.43], 0.6),
    };
    Ok(Stock {
        description: format!("{:?} plywood {} mm", p.finish, p.thickness),
        color,
        roughness,
    })
}
