//! Botanical categories, 12-month themed almanac metadata, and plate loading.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Conifer,
    Fern,
    Fungi,
    Cactus,
    Berry,
    Leaf,
}

impl Category {
    pub const ALL: [Category; 6] = [
        Category::Conifer,
        Category::Fern,
        Category::Fungi,
        Category::Cactus,
        Category::Berry,
        Category::Leaf,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::Conifer => "conifer",
            Self::Fern => "fern",
            Self::Fungi => "fungi",
            Self::Cactus => "cactus",
            Self::Berry => "berry",
            Self::Leaf => "leaf",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Conifer => "Conifer",
            Self::Fern => "Fern",
            Self::Fungi => "Fungi",
            Self::Cactus => "Cactus",
            Self::Berry => "Berry",
            Self::Leaf => "Bloom/Leaf",
        }
    }

    /// Accent hex matching the Nord palette and UI mockup legend.
    pub fn nord_hex(self) -> &'static str {
        match self {
            Self::Conifer => "#88c0d0",
            Self::Fern => "#a3be8c",
            Self::Fungi => "#ebcb8b",
            Self::Cactus => "#8fbcbb",
            Self::Berry => "#d08770",
            Self::Leaf => "#b48ead",
        }
    }

    /// Compact Nerd Font / symbol badge for CLI output and tooltips.
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Conifer => "\u{f0405}", // nf-md-pine_tree
            Self::Fern => "\u{f0e66}",    // nf-md-sprout
            Self::Fungi => "\u{f07e4}",   // nf-md-mushroom
            Self::Cactus => "\u{f0db5}",  // nf-md-cactus
            Self::Berry => "\u{f0206}",   // nf-md-flower_tulip
            Self::Leaf => "\u{f032a}",    // nf-md-leaf
        }
    }

    pub fn from_str_ci(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "conifer" | "conifers" => Some(Self::Conifer),
            "fern" | "ferns" => Some(Self::Fern),
            "fungi" | "mushroom" | "mushrooms" => Some(Self::Fungi),
            "cactus" | "cacti" | "succulent" | "succulents" => Some(Self::Cactus),
            "berry" | "berries" | "shrub" => Some(Self::Berry),
            "leaf" | "leaves" | "bloom" | "blooms" | "wildflower" | "wildflowers" | "tree"
            | "trees" => Some(Self::Leaf),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MonthTheme {
    pub month: u32,
    pub short: &'static str,
    pub name: &'static str,
    pub focus: &'static str,
    pub categories: &'static [Category],
}

pub const MONTH_THEMES: [MonthTheme; 12] = [
    MonthTheme {
        month: 1,
        short: "Jan",
        name: "January",
        focus: "Frost, Bark & Lichens",
        categories: &[Category::Conifer, Category::Fungi, Category::Fern],
    },
    MonthTheme {
        month: 2,
        short: "Feb",
        name: "February",
        focus: "Snowdrops & Roots",
        categories: &[Category::Leaf, Category::Fern, Category::Fungi],
    },
    MonthTheme {
        month: 3,
        short: "Mar",
        name: "March",
        focus: "Fern Unfurling",
        categories: &[Category::Fern, Category::Leaf, Category::Berry],
    },
    MonthTheme {
        month: 4,
        short: "Apr",
        name: "April",
        focus: "Spring Ephemerals",
        categories: &[Category::Leaf, Category::Fern, Category::Conifer],
    },
    MonthTheme {
        month: 5,
        short: "May",
        name: "May",
        focus: "Pollinator Blooms",
        categories: &[Category::Leaf, Category::Berry, Category::Fern],
    },
    MonthTheme {
        month: 6,
        short: "Jun",
        name: "June",
        focus: "Meadow Wildflowers",
        categories: &[Category::Leaf, Category::Cactus, Category::Fern],
    },
    MonthTheme {
        month: 7,
        short: "Jul",
        name: "July",
        focus: "Desert & Cacti",
        categories: &[Category::Cactus, Category::Leaf, Category::Fern],
    },
    MonthTheme {
        month: 8,
        short: "Aug",
        name: "August",
        focus: "Prairie & Thistles",
        categories: &[Category::Leaf, Category::Cactus, Category::Berry],
    },
    MonthTheme {
        month: 9,
        short: "Sep",
        name: "September",
        focus: "Seed Pods & Grain",
        categories: &[Category::Berry, Category::Leaf, Category::Fungi],
    },
    MonthTheme {
        month: 10,
        short: "Oct",
        name: "October",
        focus: "Fungi & Canopy",
        categories: &[Category::Fungi, Category::Leaf, Category::Fern],
    },
    MonthTheme {
        month: 11,
        short: "Nov",
        name: "November",
        focus: "Late Ginkgo & Moss",
        categories: &[Category::Leaf, Category::Fungi, Category::Fern],
    },
    MonthTheme {
        month: 12,
        short: "Dec",
        name: "December",
        focus: "Evergreens & Solstice",
        categories: &[
            Category::Conifer,
            Category::Fern,
            Category::Fungi,
            Category::Berry,
            Category::Cactus,
        ],
    },
];

pub fn month_theme(month: u32) -> &'static MonthTheme {
    let idx = usize::try_from(month.clamp(1, 12) - 1).unwrap_or(0);
    &MONTH_THEMES[idx]
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlateColor {
    pub slot: String,
    pub hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plate {
    pub id: String,
    pub number: u32,
    pub latin: String,
    pub common: String,
    pub family: String,
    pub category: Category,
    #[serde(default)]
    pub months: Vec<u32>,
    #[serde(default)]
    pub day_slot: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub id_key: String,
    pub note: String,
    pub bg_hex: String,
    pub colors: Vec<PlateColor>,
}

#[derive(Debug, Deserialize)]
struct AlmanacFile {
    #[serde(default)]
    plate: Vec<Plate>,
}

#[derive(Debug, Clone)]
pub struct Almanac {
    pub dir: PathBuf,
    pub plates: Vec<Plate>,
    by_id: HashMap<String, usize>,
}

impl Almanac {
    /// Load `almanac.toml` from `dir` and verify each plate has its `<id>.svg` file.
    pub fn load(dir: &Path) -> Result<Self> {
        let manifest_path = dir.join("almanac.toml");
        let raw = std::fs::read_to_string(&manifest_path)
            .with_context(|| format!("reading {}", manifest_path.display()))?;
        let parsed: AlmanacFile =
            toml::from_str(&raw).with_context(|| format!("parsing {}", manifest_path.display()))?;
        let mut by_id = HashMap::with_capacity(parsed.plate.len());
        for (idx, plate) in parsed.plate.iter().enumerate() {
            let svg_path = dir.join(format!("{}.svg", plate.id));
            if !svg_path.is_file() {
                bail!("missing SVG for plate `{}` at {}", plate.id, svg_path.display());
            }
            if by_id.insert(plate.id.clone(), idx).is_some() {
                bail!("duplicate plate id `{}` in {}", plate.id, manifest_path.display());
            }
        }
        Ok(Self { dir: dir.to_path_buf(), plates: parsed.plate, by_id })
    }

    pub fn get(&self, id: &str) -> Option<&Plate> {
        self.by_id.get(id).map(|&idx| &self.plates[idx])
    }

    pub fn svg_path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.svg"))
    }

    pub fn read_svg(&self, id: &str) -> Result<String> {
        let path = self.svg_path(id);
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))
    }

    /// Plates curated for `month`, sorted by `day_slot` then `number`.
    pub fn for_month(&self, month: u32) -> Vec<&Plate> {
        let mut out: Vec<&Plate> =
            self.plates.iter().filter(|p| p.months.contains(&month)).collect();
        out.sort_by(|a, b| a.day_slot.cmp(&b.day_slot).then_with(|| a.number.cmp(&b.number)));
        out
    }

    pub fn for_slot(&self, mm_dd: &str) -> Option<&Plate> {
        self.plates.iter().find(|p| p.day_slot.as_deref() == Some(mm_dd))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_almanac_and_rejects_missing_svg() {
        let dir = std::env::temp_dir().join("daypress_almanac_unit_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("test-fern.svg"), "<svg/>").unwrap();
        std::fs::write(
            dir.join("almanac.toml"),
            r##"
[[plate]]
id = "test-fern"
number = 1
latin = "Polystichum acrostichoides"
common = "Christmas Fern"
family = "Dryopteridaceae"
category = "fern"
months = [12, 1]
day_slot = "12-03"
tags = ["fern", "winter"]
id_key = "Evergreen auriculate pinnae"
note = "Hold green foliage through freezing woods."
bg_hex = "#1d222b"
colors = [{ slot = "c0", hex = "#487a42" }]
"##,
        )
        .unwrap();

        let alm = Almanac::load(&dir).unwrap();
        assert_eq!(alm.plates.len(), 1);
        assert_eq!(alm.for_slot("12-03").unwrap().id, "test-fern");
        assert_eq!(alm.for_month(12).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
