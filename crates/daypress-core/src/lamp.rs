//! Waybar lamp output (`one JSON object per line`).

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::almanac::Almanac;
use crate::config::{Config, CycleMode};
use crate::oklch::ThemePreset;
use crate::paths;
use crate::state::State;

/// What Daypress reads from disk, each part with its own failure, so a broken
/// one shows as broken rather than as defaults.
pub struct Loaded {
    pub cfg: Config,
    pub plates_dir: std::path::PathBuf,
    pub almanac: Option<Almanac>,
    pub state: State,
    pub errors: Vec<String>,
}

impl Loaded {
    pub fn read() -> Self {
        let mut errors = Vec::new();
        let cfg = Config::load(&paths::config_file()).unwrap_or_else(|e| {
            errors.push(format!("{e:#}"));
            Config::default()
        });
        let plates_dir = paths::resolve_plates_dir(&cfg);
        let almanac = Almanac::load(&plates_dir).map_err(|e| errors.push(format!("{e:#}"))).ok();
        let state = State::load(&paths::state_file()).unwrap_or_else(|e| {
            errors.push(format!("{e:#}"));
            State::default()
        });
        let theme = state.theme_override.as_deref().unwrap_or(&cfg.theme);
        if let Err(e) = ThemePreset::parse(theme, cfg.custom_bg.as_deref()) {
            errors.push(format!("{e:#}"));
        }
        Self { cfg, plates_dir, almanac, state, errors }
    }

    pub fn lamp(&self, today: NaiveDate) -> Lamp {
        match self.errors.first() {
            Some(e) => Lamp::broken(e),
            None => Lamp::build(self.almanac.as_ref(), &self.state, &self.cfg, today),
        }
    }
}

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
    /// The lamp for a setup that can't be read.
    pub fn broken(error: &str) -> Self {
        Self {
            text: format!("{LEAF} !"),
            alt: "error".into(),
            class: "error".into(),
            tooltip: format!("Daypress needs attention\n{error}\nRun `daypress doctor`"),
        }
    }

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

        let month_theme = crate::almanac::month_theme(today.month());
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
                    "{} ({}) - {} unseen plates left\nClick for board, right swaps, middle pins",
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::almanac::Category;
    use crate::almanac::testing::{load, plate};

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()
    }

    #[test]
    fn classes_follow_the_state() {
        let (_dir, alm) = load(&[
            plate("a", 1, Category::Fern, Some("12-01")),
            plate("b", 2, Category::Fern, Some("12-02")),
        ]);
        let mut cfg = Config { min_stock_days: 0, ..Config::default() };
        let mut st = State::default();
        assert_eq!(Lamp::build(Some(&alm), &st, &cfg, today()).class, "armed");
        st.record_applied("a", today());
        assert_eq!(Lamp::build(Some(&alm), &st, &cfg, today()).class, "armed");
        cfg.min_stock_days = 5;
        let low = Lamp::build(Some(&alm), &st, &cfg, today());
        assert_eq!((low.class.as_str(), low.text.as_str()), ("low", "\u{f032a} 1"));
        assert!(low.tooltip.contains("right swaps, middle pins"));
        st.pinned_plate = Some("a".into());
        assert_eq!(Lamp::build(Some(&alm), &st, &cfg, today()).class, "pinned");
        st.last_error = Some("boom".into());
        assert_eq!(Lamp::build(Some(&alm), &st, &cfg, today()).class, "error");
        assert_eq!(Lamp::build(None, &State::default(), &cfg, today()).class, "error");
    }

    #[test]
    fn a_broken_setup_is_one_escaped_json_line() {
        let line = Lamp::broken("bad <b>\n& \"quoted\"").with_pango_tooltip().to_json_line();
        assert!(!line.contains('\n'));
        let back: Lamp = serde_json::from_str(&line).unwrap();
        assert_eq!(back.class, "error");
        assert!(back.tooltip.starts_with("<b>Daypress needs attention</b>\nbad &lt;b&gt;\n&amp;"));
    }
}
