use super::*;

/// Each opening runs between panel reference planes. Positions are millionths
/// of the outer panel pitch, so resizing the case preserves the layout.
pub const GRID: u32 = 1_000_000;
pub const MAX_PARTS: usize = 128;
pub const MAX_SOLIDS: usize = 256;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Front {
    #[default]
    Open,
    Left,
    Right,
    Pair,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell {
    pub min: [u32; 2],
    pub max: [u32; 2],
    #[serde(default)]
    pub front: Front,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<Handle>,
    #[serde(default)]
    pub shelves: u8,
    /// Optional panel planes preserved when a stack is enclosed by one front.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub levels: Option<[u32; 8]>,
}
impl Cell {
    pub fn shelf_lines(self) -> impl Iterator<Item = u32> {
        (0..usize::from(self.shelves).min(8)).map(move |i| {
            if let Some(lines) = self.levels {
                lines[i]
            } else {
                self.min[1]
                    + (self.max[1] - self.min[1]) * (i as u32 + 1) / (u32::from(self.shelves) + 1)
            }
        })
    }
    pub fn inside(&self, r: Cell) -> bool {
        (0..2).all(|a| self.min[a] >= r.min[a] && self.max[a] <= r.max[a])
    }
    pub fn overlaps(&self, r: Cell) -> bool {
        (0..2).all(|a| self.min[a] < r.max[a] && self.max[a] > r.min[a])
    }
    pub fn bounds(self, b: Self) -> Self {
        Self {
            min: std::array::from_fn(|i| self.min[i].min(b.min[i])),
            max: std::array::from_fn(|i| self.max[i].max(b.max[i])),
            ..Default::default()
        }
    }
    pub fn clear(self, size: [Um; 2], t: Um) -> [Um; 2] {
        std::array::from_fn(|a| plane(self.max[a], size[a], t) - plane(self.min[a], size[a], t) - t)
    }
}
pub fn plane(coord: u32, size: Um, t: Um) -> Um {
    Um(((size.0 as i128 - t.0 as i128) * coord as i128 / GRID as i128) as i64)
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cabinet {
    pub cells: Vec<Cell>,
    #[serde(default = "bracket_price")]
    pub bracket_cents: u32,
}
fn bracket_price() -> u32 {
    45
}
impl Cabinet {
    pub fn grid(x: &[u32], y: &[u32]) -> Self {
        let mut cells = vec![];
        for row in y.windows(2) {
            for col in x.windows(2) {
                cells.push(Cell {
                    min: [col[0], row[0]],
                    max: [col[1], row[1]],
                    ..Default::default()
                });
            }
        }
        Self {
            cells,
            bracket_cents: bracket_price(),
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.cells.is_empty() || self.cells.len() > 48 {
            return Err("Use 1–48 openings".into());
        }
        let mut area = 0u64;
        for (i, c) in self.cells.iter().enumerate() {
            if c.shelves > 8
                || (0..2).any(|a| c.max[a] > GRID || c.min[a] >= c.max[a])
                || self.cells[..i].iter().any(|b| b.overlaps(*c))
            {
                return Err("Check opening boundaries, overlap and shelf count".into());
            }
            let mut prev = c.min[1];
            for level in c.shelf_lines() {
                if level <= prev || level >= c.max[1] {
                    return Err(
                        "Shelf heights must be inside the opening in ascending order".into(),
                    );
                }
                prev = level;
            }
            area += u64::from(c.max[0] - c.min[0]) * u64::from(c.max[1] - c.min[1]);
        }
        if area != u64::from(GRID).pow(2) {
            return Err("Openings must fill the cabinet".into());
        }
        Ok(())
    }
    /// Insert a local shelf or divider. The two new openings start empty.
    pub fn split(&mut self, id: usize, axis: usize, percent: u32) -> Result<(), String> {
        let mut a = *self.cells.get(id).ok_or("Select an opening")?;
        if axis > 1 || !(1..100).contains(&percent) || self.cells.len() >= 48 {
            return Err("Invalid split or opening limit reached".into());
        }
        let mid = a.min[axis] + (a.max[axis] - a.min[axis]) * percent / 100;
        if mid <= a.min[axis] {
            return Err("Opening too small".into());
        }
        a.front = Front::Open;
        a.handle = None;
        a.shelves = 0;
        a.levels = None;
        let mut b = a;
        a.max[axis] = mid;
        b.min[axis] = mid;
        self.cells[id] = a;
        self.cells.push(b);
        Ok(())
    }
    /// Merge the rectangle between opposite corners, rejecting partial cuts.
    pub fn merge(&mut self, first: usize, last: usize) -> Result<usize, String> {
        let a = self.cells.get(first).ok_or("Select a start")?;
        let b = self.cells.get(last).ok_or("Select an end")?;
        let r = a.bounds(*b);
        if first == last || self.cells.iter().any(|c| c.overlaps(r) && !c.inside(r)) {
            return Err("Select opposite corners of a rectangle of whole openings".into());
        }
        self.cells.retain(|c| !c.inside(r));
        self.cells.push(r);
        Ok(self.cells.len() - 1)
    }
    /// Retain the intermediate shelves of a single column, recessed behind a common front.
    pub fn enclose(&mut self, first: usize, last: usize, front: Front) -> Result<usize, String> {
        let mut next = self.clone();
        let id = next.merge(first, last)?;
        let merged = &mut next.cells[id];
        let mut heights = vec![];
        for c in self.cells.iter().filter(|c| c.inside(*merged)) {
            if c.min[0] != merged.min[0] || c.max[0] != merged.max[0] {
                return Err("Keeping shelves requires a single vertical stack".into());
            }
            if c.min[1] != merged.min[1] {
                heights.push(c.min[1]);
            }
            heights.extend(c.shelf_lines());
        }
        if heights.len() > 8 {
            return Err("Keep at most eight shelves per opening".into());
        }
        heights.sort_unstable();
        merged.shelves = heights.len() as u8;
        merged.front = front;
        let mut levels = [0; 8];
        levels[..heights.len()].copy_from_slice(&heights);
        merged.levels = Some(levels);
        next.validate()?;
        *self = next;
        Ok(id)
    }
    /// Move a shared grid line, preserving every adjoining edge.
    pub fn resize(&mut self, axis: usize, from: u32, to: u32) -> Result<(), String> {
        if axis > 1 || from == 0 || from >= GRID || to == 0 || to >= GRID {
            return Err("Choose an internal boundary".into());
        }
        let mut next = self.clone();
        for c in &mut next.cells {
            for edge in [&mut c.min, &mut c.max] {
                if edge[axis] == from {
                    edge[axis] = to
                }
            }
        }
        next.validate()?;
        *self = next;
        Ok(())
    }
}
impl Project {
    pub fn living_room() -> Self {
        let mut cabinet = Cabinet::grid(
            &[0, 390000, 615000, GRID],
            &[0, 335000, 510000, 670000, 830000, GRID],
        );
        for (i, front) in [Front::Pair, Front::Left, Front::Pair]
            .into_iter()
            .enumerate()
        {
            cabinet.cells[i].front = front;
            cabinet.cells[i].shelves = 1;
        }
        Self {
            width: mm(2100),
            height: mm(2200),
            depth: mm(420),
            thickness: mm(22),
            finish: Finish::Ivory,
            sku: "PLY-IVORY-22".into(),
            cabinet: Some(cabinet),
            ..Default::default()
        }
    }
    pub fn title(&self) -> &'static str {
        if self.cabinet.is_some() {
            "Living room cabinet"
        } else {
            "TV stand"
        }
    }
}
