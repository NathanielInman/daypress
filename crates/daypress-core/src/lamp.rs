//! Waybar lamp output (`one JSON object per line`).

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::almanac::Almanac;
use crate::config::{Config, CycleMode};
use crate::state::State;

/// Nerd Font `nf-md-leaf` glyph (`U+F032A`).
pub const LEAF: &str = "\u{f032a}";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lamp {
    pub text: String,
    pub alt: String,
    pub class: String,
    pub tooltip: String,
}

impl Lamp {
    pub fn build(almanac: Option<&Almanac>, state: &State, cfg: &Config, today: NaiveDate) -> Self {
        if let Some(err) = &state.last_error {
            return Self {
                text: format!("{LEAF} !"),
                alt: "error".into(),
                class: "error".into(),
                tooltip: format!("Daypress apply failed\n{err}"),
            };
        }

        let plate_info = almanac
            .and_then(|a| state.current_plate.as_deref().and_then(|id| a.get(id)).map(|p| (a, p)));

        let Some((alm, plate)) = plate_info else {
            let (class, tip) = match almanac {
                Some(a) => {
                    let unseen = state.unseen_count(a);
                    if cfg.cycle == CycleMode::Almanac && unseen < cfg.min_stock_days {
                        (
                            "low",
                            format!(
                                "Daypress low pool ({unseen} unseen left)\nRun `daypress apply`"
                            ),
                        )
                    } else {
                        (
                            "armed",
                            format!(
                                "Daypress ready ({} plates)\nRun `daypress apply`",
                                a.plates.len()
                            ),
                        )
                    }
                }
                None => {
                    ("error", "Daypress plates directory missing\nRun `daypress doctor`".into())
                }
            };
            return Self {
                text: if class == "low" { format!("{LEAF} ?") } else { LEAF.to_string() },
                alt: class.into(),
                class: class.into(),
                tooltip: tip,
            };
        };

        let month_theme =
            crate::almanac::month_theme(today.format("%m").to_string().parse().unwrap_or(12));
        let unseen = state.unseen_count(alm);
        let low_stock = cfg.cycle == CycleMode::Almanac && unseen < cfg.min_stock_days;

        if state.pinned_plate.as_deref() == Some(plate.id.as_str()) {
            return Self {
                text: format!("{LEAF} pin"),
                alt: "pinned".into(),
                class: "pinned".into(),
                tooltip: format!(
                    "Pinned: {} ({})\n{} - {}\nPool: {} unseen left",
                    plate.latin, plate.common, month_theme.short, month_theme.focus, unseen
                ),
            };
        }

        if low_stock {
            return Self {
                text: format!("{LEAF} {unseen}"),
                alt: "low".into(),
                class: "low".into(),
                tooltip: format!(
                    "{} ({}) - {} unseen plates left\nClick for board, middle swaps, right flags",
                    plate.latin, plate.common, unseen
                ),
            };
        }

        Self {
            text: LEAF.to_string(),
            alt: "armed".into(),
            class: "armed".into(),
            tooltip: format!(
                "{} ({})\n{} - {} | {}/{} plates ready",
                plate.latin,
                plate.common,
                month_theme.short,
                month_theme.focus,
                unseen,
                alm.plates.len()
            ),
        }
    }

    /// Waybar reads custom tooltips as Pango markup: escape XML entities and bold the first line.
    pub fn with_pango_tooltip(mut self) -> Self {
        let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let mut lines = self.tooltip.lines();
        let first = lines.next().map(|l| format!("<b>{}</b>", esc(l))).unwrap_or_default();
        let rest: Vec<String> = lines.map(esc).collect();
        self.tooltip = std::iter::once(first).chain(rest).collect::<Vec<_>>().join("\n");
        self
    }

    pub fn to_json_line(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}
