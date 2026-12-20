//! All persisted lengths are integer micrometres. Origin: lower left rear, +Z forward.
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Um(pub i64);
impl std::fmt::Display for Um {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let n = self.0.unsigned_abs();
        write!(
            f,
            "{}{}.{:03}",
            if self.0 < 0 { "-" } else { "" },
            n / 1000,
            n % 1000
        )
    }
}
impl std::ops::Add for Um {
    type Output = Self;
    fn add(self, r: Self) -> Self {
        Self(self.0 + r.0)
    }
}
impl std::ops::Sub for Um {
    type Output = Self;
    fn sub(self, r: Self) -> Self {
        Self(self.0 - r.0)
    }
}
pub const fn mm(n: i64) -> Um {
    Um(n * 1000)
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub version: u8,
    pub width: Um,
    pub height: Um,
    pub depth: Um,
    pub bays: u8,
    pub thickness: Um,
    pub kerf: Um,
    pub sheet: [Um; 2],
    pub finish: Finish,
    pub supplier: String,
    pub sku: String,
    pub sheet_cents: u32,
    pub screw_cents: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Finish {
    Oak,
    Walnut,
    Birch,
}
impl Default for Project {
    fn default() -> Self {
        Self {
            version: 1,
            width: mm(1400),
            height: mm(460),
            depth: mm(400),
            bays: 3,
            thickness: mm(18),
            kerf: Um(3200),
            sheet: [mm(2440), mm(1220)],
            finish: Finish::Oak,
            supplier: "Local".into(),
            sku: "PLY-OAK-18".into(),
            sheet_cents: 9500,
            screw_cents: 8,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Bottom,
    Upright,
    Top,
    Back,
}
#[derive(Clone, Debug)]
pub struct Panel {
    pub name: String,
    pub role: Role,
    pub origin: [Um; 3],
    pub size: [Um; 3],
}
impl Panel {
    /// Grain runs along the first coordinate.
    pub fn blank(&self) -> [Um; 2] {
        let [x, y, z] = self.size;
        match self.role {
            Role::Upright => [y, z],
            Role::Back => [x, y],
            _ => [x, z],
        }
    }
}
