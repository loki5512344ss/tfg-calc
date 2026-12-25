//! Metals, alloys and anvil recipes of the modpack, built into the program.

use serde::Deserialize;

use crate::alloy::{INGOT, Part};
use crate::forge::Rule;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metal {
    pub id: String,
    pub name: String,
    /// `#rrggbb`.
    pub color: String,
    #[serde(default)]
    pub ores: Vec<Ore>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ore {
    pub name: String,
    /// Percent of metal left after melting.
    pub purity: u32,
    /// Whether small pieces lie on the surface.
    pub small: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Alloy {
    pub metal: String,
    pub parts: Vec<Part>,
}

/// Something made on the anvil. The rules are the same for every metal.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub name: String,
    pub input: String,
    pub rules: Vec<Rule>,
}

/// Something that can be thrown into a vessel, and the mB it melts into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form {
    pub name: &'static str,
    pub amount: u32,
    /// Whether to offer it without being asked.
    pub common: bool,
}

const METAL_FORMS: [(&str, u32, bool); 6] = [
    ("Пыль", INGOT, true),
    ("Малая кучка", INGOT / 4, true),
    ("Крошечная кучка", INGOT / 9, true),
    ("Слиток", INGOT, false),
    ("Стержень", INGOT / 2, false),
    ("Самородок", INGOT / 9, false),
];

const SMALL_ORE: Form = Form { name: "Маленькая руда", amount: 16, common: true };

const ORE_FORMS: [(&str, u32, bool); 8] = [
    ("Богатая", 48, true),
    ("Обычная", 36, true),
    ("Бедная", 24, true),
    ("Дроблёная", 80, false),
    ("Очищенная", 100, false),
    ("Пыль", INGOT, false),
    ("Малая кучка", INGOT / 4, false),
    ("Крошечная кучка", INGOT / 9, false),
];

/// The forms of a metal: of the ore if given, of the pure metal otherwise.
#[must_use]
pub fn forms(ore: Option<&Ore>) -> Vec<Form> {
    let Some(ore) = ore else {
        return METAL_FORMS.map(|(name, amount, common)| Form { name, amount, common }).to_vec();
    };
    let mut forms = ORE_FORMS
        .map(|(name, base, common)| Form { name, amount: melted(base, ore.purity), common })
        .to_vec();
    if ore.small {
        forms.insert(3, SMALL_ORE);
    }
    forms
}

/// Mirrors `calcAmountOfMetalProcessed` of the modpack scripts, including its
/// habit of taking one more mB off everything that is not a whole even number.
#[must_use]
pub fn melted(base: u32, purity: u32) -> u32 {
    let exact = base * purity;
    if exact.is_multiple_of(200) { exact / 100 } else { ((exact + 50) / 100).saturating_sub(1) }
}

#[derive(Debug, Clone)]
pub struct Catalog {
    pub metals: Vec<Metal>,
    pub alloys: Vec<Alloy>,
    pub items: Vec<Item>,
}

impl Catalog {
    /// Indexes of the items whose name has every word of `query`, ignoring case and "ё".
    pub fn find_items(&self, query: &str) -> Vec<usize> {
        let query = plain(query);
        let words: Vec<&str> = query.split_whitespace().collect();
        (0..self.items.len())
            .filter(|&i| {
                let name = plain(&self.items[i].name);
                words.iter().all(|word| name.contains(word))
            })
            .collect()
    }

    /// Reads the data built into the program.
    ///
    /// # Errors
    /// Fails if a data file does not match the format.
    pub fn load() -> Result<Self, toml::de::Error> {
        #[derive(Deserialize)]
        struct Metals {
            metal: Vec<Metal>,
        }
        #[derive(Deserialize)]
        struct Alloys {
            alloy: Vec<Alloy>,
        }
        #[derive(Deserialize)]
        struct Items {
            item: Vec<Item>,
        }
        let metals: Metals = toml::from_str(include_str!("../data/metals.toml"))?;
        let alloys: Alloys = toml::from_str(include_str!("../data/alloys.toml"))?;
        let items: Items = toml::from_str(include_str!("../data/items.toml"))?;
        Ok(Self { metals: metals.metal, alloys: alloys.alloy, items: items.item })
    }

    #[must_use]
    pub fn metal(&self, id: &str) -> Option<&Metal> {
        self.metals.iter().find(|metal| metal.id == id)
    }
}

fn plain(text: &str) -> String {
    text.to_lowercase().replace('ё', "е")
}
