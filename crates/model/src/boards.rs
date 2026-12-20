use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Group {
    #[default]
    Case,
    Top,
    Base,
    Dividers,
    Shelves,
    Doors,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Decor {
    Local,
    LinhoBranco,
    Cancun,
    Antracite,
    Pietra,
    Ardosia,
    Marmore,
    Tabaco,
    Pacifico,
    Warmia,
    Natural,
    Escuro,
    Branco,
    Claro,
    Caulino,
    Caxemira,
    Areia,
    Black,
    Glaciar,
    Nordico,
    B3768,
    M6284,
    M6263,
    M760,
    F755,
    M4462,
    M6297,
    L167,
    U708,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Board {
    pub decor: Decor,
    pub thickness: Um,
    #[serde(default)]
    pub edged: bool,
}

impl Project {
    pub fn board(&self, g: Group) -> Board {
        self.boards
            .get(&g)
            .or_else(|| self.boards.get(&Group::Case))
            .copied()
            .unwrap_or(Board {
                decor: Decor::Local,
                thickness: self.thickness,
                edged: false,
            })
    }
    pub fn gauge(&self, g: Group) -> Um {
        self.board(g).thickness
    }
    pub fn panel_board(&self, b: &Panel) -> Board {
        self.board(match b.role {
            Role::Bottom => Group::Base,
            Role::Top => Group::Top,
            Role::Back => Group::Back,
            Role::Shelf => Group::Shelves,
            Role::Divider => Group::Dividers,
            Role::Upright if b.origin[0] != mm(0) && b.origin[0] + b.size[0] != self.width => {
                Group::Dividers
            }
            Role::Upright => Group::Case,
            _ => Group::Doors,
        })
    }
    pub fn axes(&self) -> [Axis; 2] {
        use Group::*;
        let side = self.gauge(Case);
        [
            Axis {
                span: self.width,
                low: side,
                high: side,
                inner: self.gauge(Dividers),
            },
            Axis {
                span: self.height,
                low: self.gauge(Base),
                high: self.gauge(Top),
                inner: self.gauge(Shelves),
            },
        ]
    }
}

/// Coordinates reference the near face of an internal panel. Subtract the
/// outside boards first so equal divisions have equal clear openings.
#[derive(Clone, Copy)]
pub struct Axis {
    span: Um,
    low: Um,
    high: Um,
    pub inner: Um,
}
impl Axis {
    pub fn pitch(self) -> Um {
        self.span - self.low - self.high + self.inner
    }
    pub fn start(self, k: u32) -> Um {
        if k == 0 {
            mm(0)
        } else {
            self.low - self.inner + plane(k, self.pitch(), mm(0))
        }
    }
    pub fn end(self, k: u32) -> Um {
        if k == 0 {
            self.low
        } else {
            self.start(k) + self.inner
        }
    }
    pub fn coordinate(self, mm: f64) -> u32 {
        ((mm * 1000. - (self.low - self.inner).0 as f64) * GRID as f64 / self.pitch().0 as f64)
            .round() as u32
    }
    pub fn clear(self, c: Cell, i: usize) -> Um {
        self.start(c.max[i]) - self.end(c.min[i])
    }
}
