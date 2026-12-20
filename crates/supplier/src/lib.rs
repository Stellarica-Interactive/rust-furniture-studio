//! Offline supplier quote from project-local price data.
use materials::Stock;
use model::Project;
pub struct Quote {
    pub item: String,
    pub cents: u64,
}
pub fn quote(p: &Project, s: &Stock, sheets: usize, screws: usize) -> Result<Quote, String> {
    for field in [&p.supplier, &p.sku] {
        if field.trim().is_empty() || field.len() > 60 || field.chars().any(char::is_control) {
            return Err("Enter a supplier and stock code (1–60 bytes each)".into());
        }
    }
    Ok(Quote {
        item: format!("{} / {} / {}", p.supplier, p.sku, s.description),
        cents: sheets as u64 * p.sheet_cents as u64 + screws as u64 * p.screw_cents as u64,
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
