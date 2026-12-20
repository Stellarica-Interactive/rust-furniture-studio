//! Offline supplier quote from project-local price data.
use materials::{Stock, Vendor};
use model::{Project, Um, mm};

pub struct Purchase {
    pub stock: Stock,
    pub sheets: usize,
    pub area_um2: u64,
    pub cents: Option<u64>,
}
impl Purchase {
    pub fn source<'a>(&self, p: &'a Project) -> &'a str {
        if self.stock.vendor == Vendor::Local {
            &p.supplier
        } else {
            self.stock.vendor.name()
        }
    }
    pub fn price(&self) -> String {
        self.cents.map_or_else(
            || "Quote required".into(),
            |v| format!("EUR {}.{:02}", v / 100, v % 100),
        )
    }
}
pub struct Quote {
    pub items: Vec<Purchase>,
    pub cents: u64,
    pub pending: bool,
    pub notes: Vec<String>,
}
pub fn check_piece(
    s: &Stock,
    name: &str,
    [w, h]: [Um; 2],
    notes: &mut Vec<String>,
) -> Result<(), String> {
    if s.vendor == Vendor::Peca
        && (!(mm(50)..=mm(2760)).contains(&w) || !(mm(50)..=mm(2000)).contains(&h))
    {
        return Err(format!(
            "{name} exceeds PeçaPronta limits of 50–2760 × 50–2000 mm"
        ));
    }
    if s.vendor == Vendor::Fabrica && h > mm(1300) {
        notes.push(format!(
            "{name} exceeds 1300 mm carrier width. Confirm collection."
        ));
    }
    if s.vendor != Vendor::Local
        && (w.0 % 1000 != 0 || h.0 % 1000 != 0)
        && !notes.iter().any(|n| n.starts_with("Fractional"))
    {
        notes.push(
            "Fractional mm cuts. Confirm precision with the supplier before ordering.".into(),
        );
    }
    Ok(())
}
pub fn quote(
    p: &Project,
    mut items: Vec<Purchase>,
    screws: usize,
    mut notes: Vec<String>,
) -> Result<Quote, String> {
    let mut cents = screws as u64 * u64::from(p.screw_cents);
    let mut pending = false;
    for item in &mut items {
        item.cents = match item.stock.vendor {
            Vendor::Local => {
                for field in [&p.supplier, &p.sku] {
                    if field.trim().is_empty()
                        || field.len() > 60
                        || field.chars().any(char::is_control)
                    {
                        return Err("Enter a supplier and stock code (1–60 bytes each)".into());
                    }
                }
                (item.stock.board.thickness == p.thickness)
                    .then_some(item.sheets as u64 * u64::from(p.sheet_cents))
            }
            Vendor::Peca => None,
            // Round once per material, after summing exact panel areas.
            Vendor::Fabrica => item.stock.rate.map(|r| {
                ((u128::from(item.area_um2) * u128::from(r) + 500_000_000_000) / 1_000_000_000_000)
                    as u64
            }),
        };
        pending |= item.cents.is_none();
        cents += item.cents.unwrap_or_default();
    }
    if items.iter().any(|i| i.stock.vendor != Vendor::Local) {
        notes.push("Confirm stock, finished dimensions, edging and hardware with supplier.".into());
    }
    if items
        .iter()
        .any(|i| i.stock.board.thickness < mm(15) || i.stock.board.thickness > mm(22))
    {
        notes.push(
            "Nonstandard thickness. Recheck screw length, hinge fixing and load capacity.".into(),
        );
    }
    Ok(Quote {
        items,
        cents,
        pending,
        notes,
    })
}
/// A single supplier stock record. Material substitutions must be made explicitly.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    pub supplier: String,
    pub sku: String,
    pub sheet: [model::Um; 2],
    pub thickness: model::Um,
    pub finish: model::Finish,
    pub sheet_cents: u32,
    pub screw_cents: u32,
}
impl Offer {
    pub fn apply(self, p: &Project) -> Result<Project, String> {
        if !p.boards.is_empty() {
            return Err("Single plywood offers require a uniform local project".into());
        }
        if self.thickness != p.thickness || self.finish != p.finish {
            return Err(format!(
                "Offer requires {:?} plywood {} mm",
                self.finish, self.thickness
            ));
        }
        Ok(Project {
            supplier: self.supplier,
            sku: self.sku,
            sheet: self.sheet,
            sheet_cents: self.sheet_cents,
            screw_cents: self.screw_cents,
            ..p.clone()
        })
    }
}
