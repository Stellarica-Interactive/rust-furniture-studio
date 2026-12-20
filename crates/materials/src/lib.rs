//! Offline cut-to-size catalogue. Prices in euro cents per square metre,
//! including IVA. Zero entries represent unavailable combinations.
use model::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vendor {
    Local,
    Peca,
    Fabrica,
}
impl Vendor {
    pub fn name(self) -> &'static str {
        match self {
            Self::Local => "Local",
            Self::Peca => "PeçaPronta",
            Self::Fabrica => "A Minha Fábrica",
        }
    }
    pub fn url(self, t: Um) -> String {
        match self{
 Self::Local=>String::new(),
 Self::Peca=>"https://pecapronta.pt/configurar".into(),
 Self::Fabrica if t==mm(8)=>"https://aminhafabrica.pt/produto/placa-de-madeira-melamina-8mm-para-corte-a-medida-varias-cores/".into(),
 Self::Fabrica=>format!("https://aminhafabrica.pt/produto/placa-de-madeira-melamina-{}mm/",t.0/1000),
 }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pattern {
    Wood,
    Solid,
    Linen,
    Stone,
}
pub struct Sample {
    pub decor: Decor,
    pub name: &'static str,
    pub pattern: Pattern,
    pub rgb: [u8; 3],
    // AMF 10, 19, 19 edged, 30 and 30 edged. PeçaPronta quotes on request.
    rates: Option<[u32; 5]>,
}
impl Sample {
    pub fn vendor(&self) -> Vendor {
        if self.rates.is_some() {
            Vendor::Fabrica
        } else {
            Vendor::Peca
        }
    }
    pub fn rate(&self, t: Um, edged: bool) -> Option<u32> {
        let rates = self.rates?;
        let v = match (t.0, edged) {
            (8000, false) if self.decor == Decor::U708 => 1015,
            (10000, false) => rates[0],
            (19000, e) => rates[1 + usize::from(e)],
            (30000, e) => rates[3 + usize::from(e)],
            _ => 0,
        };
        (v > 0).then_some(v)
    }
    pub fn accepts(&self, t: Um, edged: bool) -> bool {
        if self.rates.is_none() {
            !edged && matches!(t.0, 8000 | 16000 | 19000)
        } else {
            self.rate(t, edged).is_some()
        }
    }
}
pub static SAMPLES: &[Sample] = &[
    Sample {
        decor: Decor::LinhoBranco,
        name: "Linho branco",
        pattern: Pattern::Linen,
        rgb: [230, 227, 217],
        rates: None,
    },
    Sample {
        decor: Decor::Cancun,
        name: "Linho Cancun",
        pattern: Pattern::Linen,
        rgb: [181, 163, 140],
        rates: None,
    },
    Sample {
        decor: Decor::Antracite,
        name: "Linho antracite",
        pattern: Pattern::Linen,
        rgb: [80, 78, 76],
        rates: None,
    },
    Sample {
        decor: Decor::Pietra,
        name: "Pietra Grigia Preta",
        pattern: Pattern::Stone,
        rgb: [57, 57, 57],
        rates: None,
    },
    Sample {
        decor: Decor::Ardosia,
        name: "Ardósia Cupria",
        pattern: Pattern::Stone,
        rgb: [124, 99, 85],
        rates: None,
    },
    Sample {
        decor: Decor::Marmore,
        name: "Mármore Cristal Branco",
        pattern: Pattern::Stone,
        rgb: [228, 224, 220],
        rates: None,
    },
    Sample {
        decor: Decor::Tabaco,
        name: "Nogueira Pacífico Tabaco",
        pattern: Pattern::Wood,
        rgb: [108, 80, 61],
        rates: None,
    },
    Sample {
        decor: Decor::Pacifico,
        name: "Nogueira Pacífico Natural",
        pattern: Pattern::Wood,
        rgb: [196, 158, 118],
        rates: None,
    },
    Sample {
        decor: Decor::Warmia,
        name: "Nogueira Warmia Castanho",
        pattern: Pattern::Wood,
        rgb: [134, 81, 51],
        rates: None,
    },
    Sample {
        decor: Decor::Natural,
        name: "Carvalho Natural",
        pattern: Pattern::Wood,
        rgb: [200, 156, 114],
        rates: None,
    },
    Sample {
        decor: Decor::Escuro,
        name: "Carvalho Castanho Escuro",
        pattern: Pattern::Wood,
        rgb: [80, 59, 49],
        rates: None,
    },
    Sample {
        decor: Decor::Branco,
        name: "Carvalho Branco",
        pattern: Pattern::Wood,
        rgb: [236, 223, 209],
        rates: None,
    },
    Sample {
        decor: Decor::Claro,
        name: "Carvalho Natural Claro",
        pattern: Pattern::Wood,
        rgb: [221, 193, 153],
        rates: None,
    },
    Sample {
        decor: Decor::Caulino,
        name: "Branco Caulino",
        pattern: Pattern::Solid,
        rgb: [246, 243, 235],
        rates: None,
    },
    Sample {
        decor: Decor::Caxemira,
        name: "Cinza Caxemira",
        pattern: Pattern::Solid,
        rgb: [191, 183, 174],
        rates: None,
    },
    Sample {
        decor: Decor::Areia,
        name: "Bege Areia",
        pattern: Pattern::Solid,
        rgb: [212, 198, 174],
        rates: None,
    },
    Sample {
        decor: Decor::Black,
        name: "Soft Black",
        pattern: Pattern::Solid,
        rgb: [37, 37, 41],
        rates: None,
    },
    Sample {
        decor: Decor::Glaciar,
        name: "Azul Glaciar",
        pattern: Pattern::Solid,
        rgb: [181, 203, 208],
        rates: None,
    },
    Sample {
        decor: Decor::Nordico,
        name: "Azul Nórdico",
        pattern: Pattern::Solid,
        rgb: [69, 94, 112],
        rates: None,
    },
    Sample {
        decor: Decor::B3768,
        name: "Branco Liso B3768 (B010) Innovus",
        pattern: Pattern::Solid,
        rgb: [243, 239, 224],
        rates: Some([1350, 1610, 2260, 2210, 3410]),
    },
    Sample {
        decor: Decor::M6284,
        name: "Carvalho Biscuit M6284 Innovus",
        pattern: Pattern::Wood,
        rgb: [203, 164, 126],
        rates: Some([1560, 1899, 2555, 2410, 3610]),
    },
    Sample {
        decor: Decor::M6263,
        name: "Carvalho Salerno M6263 Innovus",
        pattern: Pattern::Wood,
        rgb: [174, 137, 104],
        rates: Some([1560, 1899, 2555, 2410, 3610]),
    },
    Sample {
        decor: Decor::M760,
        name: "Cerejeira M760 Innovus",
        pattern: Pattern::Wood,
        rgb: [136, 92, 57],
        rates: Some([1460, 1899, 2555, 2315, 3510]),
    },
    Sample {
        decor: Decor::F755,
        name: "Linho Cinza Agadir F755 Innovus",
        pattern: Pattern::Linen,
        rgb: [145, 132, 118],
        rates: Some([1460, 1899, 2555, 2315, 3510]),
    },
    Sample {
        decor: Decor::M4462,
        name: "Nogueira Lyon Walnut M4462 Innovus",
        pattern: Pattern::Wood,
        rgb: [105, 67, 38],
        rates: Some([1560, 1899, 2555, 2410, 3610]),
    },
    Sample {
        decor: Decor::M6297,
        name: "Yaki M6297 Innovus",
        pattern: Pattern::Wood,
        rgb: [53, 41, 33],
        rates: Some([0, 1899, 2555, 0, 0]),
    },
    Sample {
        decor: Decor::L167,
        name: "Cinza Escuro L167 Innovus",
        pattern: Pattern::Solid,
        rgb: [72, 70, 65],
        rates: Some([0, 1899, 2555, 0, 0]),
    },
    Sample {
        decor: Decor::U708,
        name: "Cinza Claro U708 Egger",
        pattern: Pattern::Solid,
        rgb: [176, 175, 171],
        rates: Some([0, 1655, 2315, 3780, 4980]),
    },
];
pub fn sample(d: Decor) -> Option<&'static Sample> {
    SAMPLES.iter().find(|s| s.decor == d)
}
pub struct Stock {
    pub board: Board,
    pub description: String,
    pub color: [f32; 3],
    pub roughness: f32,
    pub pattern: Pattern,
    pub vendor: Vendor,
    pub rate: Option<u32>,
}
pub fn resolve(p: &Project, b: Board) -> Result<Stock, String> {
    let t = b.thickness;
    if let Some(s) = sample(b.decor) {
        if !s.accepts(t, b.edged) {
            return Err(format!(
                "{} is unavailable at {t} mm with the selected edging",
                s.name
            ));
        }
        return Ok(Stock {
            board: b,
            description: format!(
                "{} · {} mm · {}",
                s.name,
                t.0 / 1000,
                if b.edged { "4 lados" } else { "sem orla" }
            ),
            color: s.rgb.map(|n| (f32::from(n) / 255.).powf(2.2)),
            roughness: if s.pattern == Pattern::Solid {
                0.72
            } else {
                0.52
            },
            pattern: s.pattern,
            vendor: s.vendor(),
            rate: s.rate(t, b.edged),
        });
    }
    if b.edged || !(mm(8)..=mm(30)).contains(&t) || t.0 % 2 != 0 {
        return Err("Use 8–30 mm local plywood in increments of 0.002 mm without edging".into());
    }
    let (color, roughness) = match p.finish {
        Finish::Ivory => ([0.87, 0.82, 0.71], 0.72),
        Finish::Oak => ([0.64, 0.36, 0.15], 0.48),
        Finish::Walnut => ([0.22, 0.085, 0.04], 0.37),
        Finish::Birch => ([0.84, 0.67, 0.43], 0.6),
    };
    Ok(Stock {
        board: b,
        description: format!("{:?} plywood {} mm", p.finish, t),
        color,
        roughness,
        pattern: if p.finish == Finish::Ivory {
            Pattern::Solid
        } else {
            Pattern::Wood
        },
        vendor: Vendor::Local,
        rate: None,
    })
}
pub fn validate(p: &Project) -> Result<(), String> {
    if p.sheet.iter().any(|v| !(mm(200)..=mm(6000)).contains(v))
        || !(mm(0)..=mm(10)).contains(&p.kerf)
    {
        return Err("Sheet sides must be 200–6000 mm and kerf 0–10 mm".into());
    }
    resolve(p, p.board(Group::Case))?;
    for b in p.boards.values() {
        resolve(p, *b)?;
    }
    Ok(())
}
