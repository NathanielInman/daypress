//! Drawer CSS loading plus optional Waybar palette & font inheritance.

use daypress_core::config::Config;
use daypress_core::paths;
use daypress_core::waybar::{self, BarTheme};
use gtk::gdk::Display;
use std::cell::OnceCell;

pub const STYLE_CSS: &str = include_str!("style.css");

/// The bar's background at the drawer's own opacity: bars float on a
/// transparent surface, a panel of text can't.
fn solid_panel_bg(color: &str) -> String {
    let trimmed = color.trim();
    let args = |f: &str| trimmed.strip_prefix(f).and_then(|s| s.strip_suffix(')'));
    if let Some(inner) = args("rgba(") {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() >= 3 {
            return format!("rgba({}, {}, {}, 0.96)", parts[0], parts[1], parts[2]);
        }
    }
    if let Some((base, _)) = args("alpha(").and_then(|s| s.rsplit_once(',')) {
        return format!("alpha({}, 0.96)", base.trim());
    }
    trimmed.to_string()
}

/// A `font-family` value: lists as written, a bare family name quoted.
fn font_value(raw: &str) -> String {
    let clean: String = raw.chars().filter(|c| !"{};\\".contains(*c)).collect();
    if clean.contains([',', '"', '\'']) { clean } else { format!("\"{}\"", clean.trim()) }
}

fn waybar_overrides(theme: &BarTheme, cfg: &Config) -> String {
    let mut lines = Vec::new();
    if let Some(bg) = &theme.background {
        lines.push(format!("@define-color dp_panel {};", solid_panel_bg(bg)));
    }
    if let Some(fg) = &theme.foreground {
        lines.push(format!("@define-color dp_fg {fg};"));
    }
    if let Some(hover) = &theme.hover {
        lines.push(format!("@define-color dp_tile_hover {hover};"));
    }
    if let Some(accent) = cfg.theme_sync.accent.as_deref() {
        lines.push(format!("@define-color dp_accent {accent};"));
    } else if let Some(frost) = theme.colors.get("frost").or_else(|| theme.colors.get("cyan")) {
        lines.push(format!("@define-color dp_accent {frost};"));
    }
    if let Some(ok) = theme.colors.get("ok").or_else(|| theme.colors.get("green")) {
        lines.push(format!("@define-color dp_ok {ok};"));
    }
    if let Some(warn) = theme.colors.get("held").or_else(|| theme.colors.get("yellow")) {
        lines.push(format!("@define-color dp_held {warn};"));
    }
    if let Some(bad) = theme.colors.get("bad").or_else(|| theme.colors.get("red")) {
        lines.push(format!("@define-color dp_bad {bad};"));
    }
    let font = cfg.theme_sync.font.as_deref().or(theme.font.as_deref());
    if let Some(f) = font
        && !f.is_empty()
    {
        lines.push(format!(
            "window.daypress, window.daypress * {{ font-family: {}; }}\n\
             window.daypress .species-latin {{ font-family: serif; }}",
            font_value(f)
        ));
    }
    lines.join("\n")
}

/// The three stylesheets, created once and reloaded in place: a provider that
/// is added again on every restyle would keep its old rules forever.
struct Providers {
    waybar: gtk::CssProvider,
    user: gtk::CssProvider,
}

impl Providers {
    fn install(display: &Display) -> Self {
        let add = |priority: u32| {
            let p = gtk::CssProvider::new();
            gtk::style_context_add_provider_for_display(display, &p, priority);
            p
        };
        add(gtk::STYLE_PROVIDER_PRIORITY_APPLICATION).load_from_string(STYLE_CSS);
        Self {
            waybar: add(gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1),
            user: add(gtk::STYLE_PROVIDER_PRIORITY_USER),
        }
    }
}

thread_local! {
    static PROVIDERS: OnceCell<Providers> = const { OnceCell::new() };
}

/// Load (or reload) the Waybar and user styles over the built-in stylesheet.
pub fn apply(cfg: &Config) {
    let Some(display) = Display::default() else { return };
    let waybar_css = (cfg.theme_sync.from == "waybar")
        .then(waybar::load_theme)
        .flatten()
        .map(|wb| waybar_overrides(&wb, cfg))
        .unwrap_or_default();
    let user_css = std::fs::read_to_string(paths::style_file()).unwrap_or_default();
    PROVIDERS.with(|p| {
        let p = p.get_or_init(|| Providers::install(&display));
        p.waybar.load_from_string(&waybar_css);
        p.user.load_from_string(&user_css);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_floating_bar_still_gives_a_solid_panel() {
        assert_eq!(solid_panel_bg("rgba(40, 42, 46, 0)"), "rgba(40, 42, 46, 0.96)");
        assert_eq!(solid_panel_bg("alpha(#282a2e, 0.1)"), "alpha(#282a2e, 0.96)");
        assert_eq!(solid_panel_bg("#282a2e"), "#282a2e");
    }

    #[test]
    fn overrides_never_name_a_color_the_board_lacks() {
        let wb = waybar::parse_style(
            "@define-color nord0 #2e3440; @define-color bar @nord0; @define-color red @gone;\n\
             * { font-family: PragmataPro Liga; } window#waybar { background: @bar; }",
        );
        let css = waybar_overrides(&wb, &Config::default());
        assert!(css.contains("@define-color dp_panel #2e3440;"), "{css}");
        assert!(css.contains("font-family: \"PragmataPro Liga\";"), "{css}");
        assert!(!css.contains("@nord0") && !css.contains("dp_bad"), "{css}");
    }

    #[test]
    fn fonts_are_quoted_unless_they_are_a_list() {
        assert_eq!(font_value("Fira Code"), "\"Fira Code\"");
        assert_eq!(font_value("Fira Code, monospace"), "Fira Code, monospace");
        assert_eq!(font_value("x; } * { color: red"), "\"x  *  color: red\"");
    }
}
