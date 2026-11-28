//! Persistent rotation state, seasonal resolution, and stock alerts.

use anyhow::{Context, Result};
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use crate::almanac::{Almanac, Category, Plate};
use crate::config::CycleMode;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub current_plate: Option<String>,
    pub current_date: Option<String>,
    pub pinned_plate: Option<String>,
    pub seen: Vec<String>,
    pub flagged: BTreeMap<String, String>,
    pub day_overrides: BTreeMap<String, String>,
    pub weights: BTreeMap<Category, u8>,
    pub last_error: Option<String>,
    pub theme_override: Option<String>,
    pub show_card_override: Option<bool>,
}

impl Default for State {
    fn default() -> Self {
        let mut weights = BTreeMap::new();
        for c in Category::ALL {
            weights.insert(c, 1);
        }
        Self {
            current_plate: None,
            current_date: None,
            pinned_plate: None,
            seen: Vec::new(),
            flagged: BTreeMap::new(),
            day_overrides: BTreeMap::new(),
            weights,
            last_error: None,
            theme_override: None,
            show_card_override: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionReason {
    Pinned,
    Override,
    ScheduledSlot,
    WeightedSeason,
    FallbackPool,
}

#[derive(Debug, Clone)]
pub struct PlateChoice<'a> {
    pub plate: &'a Plate,
    pub reason: SelectionReason,
}

pub fn mm_dd_key(date: NaiveDate) -> String {
    format!("{:02}-{:02}", date.month(), date.day())
}

pub fn yyyy_mm_dd(date: NaiveDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
}

impl State {
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read_to_string(path) {
            Ok(raw) => {
                serde_json::from_str(&raw).with_context(|| format!("parsing {}", path.display()))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    pub fn save_atomic(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        let raw = serde_json::to_string_pretty(self)?;
        std::fs::write(&tmp, format!("{raw}\n"))?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    pub fn weight(&self, cat: Category) -> u8 {
        *self.weights.get(&cat).unwrap_or(&1)
    }

    pub fn is_flagged(&self, id: &str) -> bool {
        self.flagged.contains_key(id)
    }

    pub fn unseen_count(&self, almanac: &Almanac) -> usize {
        let seen_set: HashSet<&str> = self.seen.iter().map(String::as_str).collect();
        almanac
            .plates
            .iter()
            .filter(|p| !self.is_flagged(&p.id) && !seen_set.contains(p.id.as_str()))
            .count()
    }

    /// Resolve which plate belongs on `date` cleanly without side effects.
    pub fn resolve_plate<'a>(
        &self,
        almanac: &'a Almanac,
        date: NaiveDate,
        cycle: CycleMode,
    ) -> Option<PlateChoice<'a>> {
        if let Some(pin_id) = &self.pinned_plate
            && let Some(p) = almanac.get(pin_id)
            && !self.is_flagged(&p.id)
        {
            return Some(PlateChoice { plate: p, reason: SelectionReason::Pinned });
        }

        let slot = mm_dd_key(date);
        if let Some(ov_id) = self.day_overrides.get(&slot)
            && let Some(p) = almanac.get(ov_id)
            && !self.is_flagged(&p.id)
        {
            return Some(PlateChoice { plate: p, reason: SelectionReason::Override });
        }

        if let Some(p) = almanac.for_slot(&slot)
            && !self.is_flagged(&p.id)
        {
            return Some(PlateChoice { plate: p, reason: SelectionReason::ScheduledSlot });
        }

        let month = date.month();
        let seen_set: HashSet<&str> = self.seen.iter().map(String::as_str).collect();
        let unflagged_month: Vec<&Plate> =
            almanac.for_month(month).into_iter().filter(|p| !self.is_flagged(&p.id)).collect();

        let unseen_month: Vec<&Plate> = if cycle == CycleMode::Almanac {
            unflagged_month.iter().copied().filter(|p| !seen_set.contains(p.id.as_str())).collect()
        } else {
            unflagged_month.clone()
        };

        let candidates = if !unseen_month.is_empty() { unseen_month } else { unflagged_month };
        if let Some(picked) = self.pick_weighted(&candidates, date.ordinal() as usize) {
            return Some(PlateChoice { plate: picked, reason: SelectionReason::WeightedSeason });
        }

        let any_unseen: Vec<&Plate> = almanac
            .plates
            .iter()
            .filter(|p| !self.is_flagged(&p.id) && !seen_set.contains(p.id.as_str()))
            .collect();
        let any_unflagged: Vec<&Plate> =
            almanac.plates.iter().filter(|p| !self.is_flagged(&p.id)).collect();
        let pool = if !any_unseen.is_empty() { any_unseen } else { any_unflagged };
        self.pick_weighted(&pool, date.ordinal() as usize)
            .map(|plate| PlateChoice { plate, reason: SelectionReason::FallbackPool })
    }

    fn pick_weighted<'a>(&self, pool: &[&'a Plate], seed: usize) -> Option<&'a Plate> {
        if pool.is_empty() {
            return None;
        }
        let mut weighted: Vec<&Plate> = Vec::new();
        for &p in pool {
            let w = self.weight(p.category) as usize;
            for _ in 0..w {
                weighted.push(p);
            }
        }
        if weighted.is_empty() {
            return Some(pool[seed % pool.len()]);
        }
        Some(weighted[seed % weighted.len()])
    }

    /// Record `id` as shown for `date` and clear any transient apply error.
    pub fn record_applied(&mut self, id: &str, date: NaiveDate) {
        self.current_plate = Some(id.to_string());
        self.current_date = Some(yyyy_mm_dd(date));
        if !self.seen.iter().any(|s| s == id) {
            self.seen.push(id.to_string());
        }
        self.last_error = None;
    }

    /// Swap manually to another candidate plate for `date` and persist as today's override.
    pub fn next_plate(&mut self, almanac: &Almanac, date: NaiveDate) -> Option<String> {
        let cur = self.current_plate.as_deref();
        let seen_set: HashSet<&str> = self.seen.iter().map(String::as_str).collect();
        let month = date.month();

        let month_pool: Vec<&Plate> = almanac
            .for_month(month)
            .into_iter()
            .filter(|p| {
                !self.is_flagged(&p.id) && Some(p.id.as_str()) != cur && self.weight(p.category) > 0
            })
            .collect();
        let unseen_month: Vec<&Plate> =
            month_pool.iter().copied().filter(|p| !seen_set.contains(p.id.as_str())).collect();

        let fallback_all: Vec<&Plate> = almanac
            .plates
            .iter()
            .filter(|p| !self.is_flagged(&p.id) && Some(p.id.as_str()) != cur)
            .collect();

        let chosen = unseen_month
            .first()
            .or_else(|| month_pool.first())
            .or_else(|| fallback_all.first())
            .copied()
            .map(|p| p.id.clone())?;

        self.pinned_plate = None;
        self.day_overrides.insert(mm_dd_key(date), chosen.clone());
        self.record_applied(&chosen, date);
        Some(chosen)
    }

    /// Validate whether at least `min_days` of unseen (or annual) plates remain ready.
    pub fn stock_check(
        &self,
        almanac: &Almanac,
        min_days: usize,
        cycle: CycleMode,
    ) -> Result<(), String> {
        let unflagged = almanac.plates.iter().filter(|p| !self.is_flagged(&p.id)).count();
        if unflagged == 0 {
            return Err("no usable unflagged botanical plates in almanac".into());
        }
        if cycle == CycleMode::Annual && unflagged >= 365 {
            return Ok(());
        }
        let unseen = self.unseen_count(almanac);
        if unseen < min_days {
            return Err(format!(
                "{unseen} unseen plate{} left in daypress almanac (minimum: {min_days})",
                if unseen == 1 { "" } else { "s" }
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::almanac::PlateColor;

    fn dummy_plate(id: &str, num: u32, cat: Category, slot: Option<&str>) -> Plate {
        Plate {
            id: id.into(),
            number: num,
            latin: format!("Species {id}"),
            common: id.into(),
            family: "Testaceae".into(),
            category: cat,
            months: vec![12],
            day_slot: slot.map(str::to_string),
            tags: vec![cat.slug().into()],
            id_key: "key".into(),
            note: "note".into(),
            bg_hex: "#1d222b".into(),
            colors: vec![PlateColor { slot: "c0".into(), hex: "#487a42".into() }],
        }
    }

    #[test]
    fn resolves_pin_then_override_then_slot_and_flags() {
        let dir = std::env::temp_dir().join("daypress_state_unit_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for id in ["a", "b", "c"] {
            std::fs::write(dir.join(format!("{id}.svg")), "<svg/>").unwrap();
        }
        let plates = [
            dummy_plate("a", 1, Category::Conifer, Some("12-01")),
            dummy_plate("b", 2, Category::Fern, Some("12-02")),
            dummy_plate("c", 3, Category::Fungi, Some("12-03")),
        ];
        let toml_s = format!(
            "{}\n",
            plates
                .iter()
                .map(|p| {
                    format!(
                        "[[plate]]\nid = {:?}\nnumber = {}\nlatin = {:?}\ncommon = {:?}\nfamily = {:?}\ncategory = {:?}\nmonths = [12]\n{}\ntags = []\nid_key = \"k\"\nnote = \"n\"\nbg_hex = \"#1d222b\"\ncolors = [{{ slot = \"c0\", hex = \"#487a42\" }}]\n",
                        p.id,
                        p.number,
                        p.latin,
                        p.common,
                        p.family,
                        p.category.slug(),
                        p.day_slot.as_ref().map(|s| format!("day_slot = {s:?}")).unwrap_or_default(),
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        );
        std::fs::write(dir.join("almanac.toml"), toml_s).unwrap();
        let alm = Almanac::load(&dir).unwrap();
        let d = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap();

        let mut st = State::default();
        assert_eq!(st.resolve_plate(&alm, d, CycleMode::Almanac).unwrap().plate.id, "b");

        st.pinned_plate = Some("a".into());
        assert_eq!(st.resolve_plate(&alm, d, CycleMode::Almanac).unwrap().plate.id, "a");

        st.flagged.insert("a".into(), "bad".into());
        assert_eq!(st.resolve_plate(&alm, d, CycleMode::Almanac).unwrap().plate.id, "b");

        assert!(st.stock_check(&alm, 2, CycleMode::Almanac).is_ok());
        assert!(st.stock_check(&alm, 3, CycleMode::Almanac).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
