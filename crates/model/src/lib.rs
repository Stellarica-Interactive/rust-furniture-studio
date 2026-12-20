//! All persisted lengths are integer micrometres. Origin: lower left rear, +Z forward.
mod boards;
mod cabinet;
pub use boards::*;
pub use cabinet::*;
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cabinet: Option<Cabinet>,
    #[serde(default)]
    pub doors: [Option<Hand>; 6],
    #[serde(default)]
    pub ornament: Ornament,
    #[serde(default)]
    pub handle: Handle,
    #[serde(default = "kit_price")]
    pub kit_cents: u32,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub boards: std::collections::BTreeMap<Group, Board>,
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
    Ivory,
}
impl Default for Project {
    fn default() -> Self {
        Self {
            version: 1,
            width: mm(1400),
            height: mm(460),
            depth: mm(400),
            bays: 3,
            cabinet: None,
            doors: [None; 6],
            ornament: Ornament::Plain,
            handle: Handle::default(),
            kit_cents: kit_price(),
            boards: Default::default(),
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
    Divider,
    Shelf,
    Front {
        support: usize,
        hand: Hand,
        opening: usize,
    },
    Door {
        bay: usize,
        hand: Hand,
    },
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
            Role::Upright | Role::Divider => [y, z],
            Role::Front { .. } => [y, x],
            Role::Back | Role::Door { .. } => [x, y],
            _ => [x, z],
        }
    }
}
fn kit_price() -> u32 {
    1200
}
pub const REVEAL: Um = mm(3);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hand {
    Left,
    Right,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ornament {
    #[default]
    Plain,
    Sunburst,
    Chevron,
    Skyline,
}

/// Door-front linework in thousandths of the face from bottom left.
/// Integer coordinates let the workshop templates and renderer share the artwork.
impl Ornament {
    pub fn lines(self) -> Vec<[i32; 4]> {
        let mut lines = vec![];
        if self == Self::Plain {
            return lines;
        }
        for m in [40, 62] {
            let t = 1000 - m;
            lines.extend([[m, m, t, m], [t, m, t, t], [t, t, m, t], [m, t, m, m]]);
        }
        for sign in [-1, 1] {
            let x = |v| 500 + sign * v;
            match self {
                Self::Sunburst => {
                    for (a, b) in [
                        (0, 938),
                        (100, 938),
                        (210, 938),
                        (340, 938),
                        (438, 880),
                        (438, 745),
                        (438, 615),
                        (438, 485),
                        (438, 355),
                        (438, 235),
                        (438, 132),
                    ] {
                        if a != 0 || sign == 1 {
                            lines.push([500, 62, x(a), b]);
                        }
                    }
                    for r in [125, 165] {
                        let mut prev = [500, 62 + r];
                        for [dx, dy] in [[383, 924], [707, 707], [924, 383], [1000, 0]] {
                            let next = [x(dx * r / 1000), 62 + dy * r / 1000];
                            lines.push([prev[0], prev[1], next[0], next[1]]);
                            prev = next;
                        }
                    }
                }
                Self::Chevron => {
                    for y in [320, 355, 505, 540, 690, 725, 875, 910] {
                        lines.push([500, y, x(375), y - 215])
                    }
                    lines.extend([[x(375), 105, x(375), 695], [x(410), 105, x(410), 895]]);
                }
                Self::Skyline => {
                    for i in 0..5 {
                        let a = 75 * i;
                        let h = 890 - i * 125;
                        lines.extend([[x(a), h, x(a + 60), h], [x(a + 60), h, x(a + 60), 110]]);
                        if i > 0 {
                            lines.push([x(a), h, x(a), 110]);
                        }
                    }
                    lines.push([500, 110, x(360), 110]);
                }
                Self::Plain => {}
            }
        }
        lines
    }
}
pub fn hinge_count(height: Um) -> usize {
    match height.0 {
        ..=900000 => 2,
        900001..=1550000 => 3,
        1550001..=2200000 => 4,
        _ => 5,
    }
}
impl Role {
    pub fn door(self) -> bool {
        matches!(self, Self::Door { .. } | Self::Front { .. })
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PullStyle {
    #[default]
    Square,
    Round,
    TBar,
    Bridge,
    Deco,
}
impl PullStyle {
    pub fn label(self) -> &'static str {
        match self {
            Self::Square => "Square knob",
            Self::Round => "Round knob",
            Self::TBar => "T-bar",
            Self::Bridge => "Bridge",
            Self::Deco => "Stepped Deco",
        }
    }
    pub fn two_bolts(self) -> bool {
        matches!(self, Self::Bridge | Self::Deco)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Metal {
    #[default]
    Brass,
    Nickel,
    Black,
}
impl Metal {
    pub fn index(self) -> usize {
        match self {
            Self::Brass => 0,
            Self::Nickel => 1,
            Self::Black => 2,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Handle {
    pub style: PullStyle,
    pub finish: Metal,
    pub horizontal: bool,
    pub pitch: Um,
}
impl Default for Handle {
    fn default() -> Self {
        Self {
            style: PullStyle::Square,
            finish: Metal::Brass,
            horizontal: false,
            pitch: mm(96),
        }
    }
}
impl Handle {
    pub fn description(self) -> String {
        let mut s = format!("{:?} {}", self.finish, self.style.label());
        if self.style.two_bolts() || self.style == PullStyle::TBar {
            s.push_str(if self.horizontal {
                " horizontal"
            } else {
                " vertical"
            });
        }
        if self.style.two_bolts() {
            s.push_str(&format!(" {} mm centres", self.pitch));
        }
        s
    }
}
