//! Forgiving reader for `~/.config/waybar/style.css` and `config.jsonc`
//! so `daypress-board` inherits Waybar colors, font, and anchor hints.

use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct BarTheme {
    pub font: Option<String>,
    pub background: Option<String>,
    pub foreground: Option<String>,
    pub border: Option<String>,
    pub hover: Option<String>,
    pub colors: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct BarLayout {
    pub position: Option<String>,
    pub height: Option<u32>,
    pub along: Option<f64>,
}

impl BarLayout {
    pub fn hint(&self) -> bar_anchor::BarHint {
        let edge = match self.position.as_deref() {
            Some("bottom") => bar_anchor::Edge::Bottom,
            Some("left") => bar_anchor::Edge::Left,
            Some("right") => bar_anchor::Edge::Right,
            _ => bar_anchor::Edge::Top,
        };
        bar_anchor::BarHint {
            edge: Some(edge),
            size: self.height.map(f64::from),
            along: self.along,
        }
    }
}

pub fn style_path() -> PathBuf {
    crate::paths::waybar_dir().join("style.css")
}

pub fn config_path() -> Option<PathBuf> {
    let dir = crate::paths::waybar_dir();
    ["config.jsonc", "config"].iter().map(|n| dir.join(n)).find(|p| p.exists())
}

pub fn load_theme() -> Option<BarTheme> {
    std::fs::read_to_string(style_path()).ok().map(|t| parse_style(&t))
}

pub fn load_layout() -> Option<BarLayout> {
    std::fs::read_to_string(config_path()?).ok().map(|t| parse_config(&t))
}

fn strip_css_comments(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find("/*") {
        out.push_str(&rest[..i]);
        match rest[i + 2..].find("*/") {
            Some(j) => rest = &rest[i + 2 + j + 2..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

fn is_hex_color(w: &str) -> bool {
    w.strip_prefix('#').is_some_and(|h| {
        [3, 4, 6, 8].contains(&h.len()) && h.bytes().all(|b| b.is_ascii_hexdigit())
    })
}

/// How deep `@define-color` aliases may chain before they count as a loop.
const ALIAS_DEPTH: usize = 8;

/// `value` with every `@name` replaced by what it stands for, or `None` when
/// one is unknown or loops.
fn resolve_aliases(value: &str, raw: &BTreeMap<String, String>, depth: usize) -> Option<String> {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(at) = rest.find('@') {
        out.push_str(&rest[..at]);
        let name_len = rest[at + 1..]
            .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-'))
            .unwrap_or(rest.len() - at - 1);
        let name = &rest[at + 1..at + 1 + name_len];
        if depth == 0 {
            return None;
        }
        out.push_str(&resolve_aliases(raw.get(name)?, raw, depth - 1)?);
        rest = &rest[at + 1 + name_len..];
    }
    out.push_str(rest);
    Some(out)
}

/// The first color in `value`, with aliases already resolved to colors.
fn first_color(value: &str, colors: &BTreeMap<String, String>) -> Option<String> {
    let value = resolve_aliases(value, colors, ALIAS_DEPTH)?;
    let lower = value.to_ascii_lowercase();
    let func = ["rgba(", "rgb(", "alpha(", "shade(", "mix(", "lighter(", "darker("]
        .iter()
        .filter_map(|f| lower.find(f))
        .min();
    let hex = value
        .split_whitespace()
        .map(|w| w.trim_end_matches([';', ',']))
        .find(|w| is_hex_color(w))
        .map(|w| (w.as_ptr() as usize - value.as_ptr() as usize, w));
    match (func, hex) {
        (f, Some((at, w))) if f.is_none_or(|f| at < f) => Some(w.to_string()),
        (Some(f), _) => {
            let mut depth = 0usize;
            for (i, c) in value[f..].char_indices() {
                match c {
                    '(' => depth += 1,
                    ')' if depth == 1 => return Some(value[f..f + i + 1].to_string()),
                    ')' => depth -= 1,
                    _ => {}
                }
            }
            None
        }
        _ => None,
    }
}

fn decl<'a>(block: &'a str, prop: &str) -> Option<&'a str> {
    for part in block.split(';') {
        if let Some((k, v)) = part.split_once(':')
            && k.trim().eq_ignore_ascii_case(prop)
        {
            return Some(v.trim());
        }
    }
    None
}

/// Split CSS into its top-level `@...;` statements and `selector { body }`
/// rules. Blocks inside at-rules (`@media`, `@keyframes`) are dropped.
fn split_rules(css: &str) -> (Vec<&str>, Vec<(&str, &str)>) {
    let (mut statements, mut rules) = (Vec::new(), Vec::new());
    let mut start = 0;
    let mut depth = 0usize;
    let mut open = 0;
    let mut quote: Option<char> = None;
    for (i, c) in css.char_indices() {
        if let Some(q) = quote {
            if c == q || c == '\n' {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            ';' if depth == 0 => {
                statements.push(css[start..i].trim());
                start = i + 1;
            }
            '{' => {
                if depth == 0 {
                    open = i;
                }
                depth += 1;
            }
            '}' if depth == 1 => {
                let sel = css[start..open].trim();
                if !sel.starts_with('@') {
                    rules.push((sel, &css[open + 1..i]));
                }
                depth = 0;
                start = i + 1;
            }
            '}' if depth == 0 => start = i + 1,
            '}' => depth -= 1,
            _ => {}
        }
    }
    (statements, rules)
}

pub fn parse_style(css: &str) -> BarTheme {
    let clean = strip_css_comments(css);
    let (statements, rules) = split_rules(&clean);
    let mut raw = BTreeMap::new();
    for s in statements {
        if let Some(rest) = s.strip_prefix("@define-color")
            && let Some((name, val)) = rest.trim().split_once(char::is_whitespace)
        {
            raw.insert(name.to_string(), val.trim().to_string());
        }
    }
    let mut theme = BarTheme::default();
    for (name, val) in &raw {
        if let Some(v) = resolve_aliases(val, &raw, ALIAS_DEPTH) {
            theme.colors.insert(name.clone(), v);
        }
    }

    for (sel, body) in rules {
        let mut selectors = sel.split(',').map(str::trim);
        let names = |want: &str| sel.split(',').any(|s| s.trim() == want);

        if names("*")
            && theme.font.is_none()
            && let Some(f) = decl(body, "font-family")
        {
            let first = f.split(',').next().unwrap_or("").trim().trim_matches(['"', '\'']);
            if !first.is_empty() && first != "monospace" {
                theme.font = Some(first.to_string());
            }
        }
        if names("window#waybar") {
            if let Some(bg) = decl(body, "background").or_else(|| decl(body, "background-color")) {
                theme.background = first_color(bg, &theme.colors).or(theme.background);
            }
            if let Some(fg) = decl(body, "color") {
                theme.foreground = first_color(fg, &theme.colors).or(theme.foreground);
            }
        }
        if theme.border.is_none()
            && let Some(b) = decl(body, "border").or_else(|| decl(body, "border-color"))
        {
            theme.border = first_color(b, &theme.colors);
        }
        if theme.hover.is_none()
            && selectors.any(|s| s.contains(":hover"))
            && let Some(bg) = decl(body, "background").or_else(|| decl(body, "background-color"))
        {
            theme.hover = first_color(bg, &theme.colors);
        }
    }
    theme
}

/// JSONC to JSON: comments and trailing commas removed, strings left alone.
fn strip_jsonc(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    let mut in_str = false;
    while let Some(c) = chars.next() {
        if in_str {
            out.push(c);
            match c {
                '\\' => out.extend(chars.next()),
                '"' => in_str = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                out.push(c);
            }
            '/' if chars.peek() == Some(&'/') => while chars.next_if(|c| *c != '\n').is_some() {},
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut prev = ' ';
                for c in chars.by_ref() {
                    if prev == '*' && c == '/' {
                        break;
                    }
                    prev = c;
                }
                out.push(' ');
            }
            '}' | ']' => {
                let end = out.trim_end().len();
                if out[..end].ends_with(',') {
                    out.truncate(end - 1);
                }
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

pub fn parse_config(raw: &str) -> BarLayout {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&strip_jsonc(raw)) else {
        return BarLayout::default();
    };
    let has_lamp = |bar: &serde_json::Value, key: &str| -> bool {
        bar.get(key)
            .and_then(|v| v.as_array())
            .is_some_and(|arr| arr.iter().any(|x| x.as_str() == Some("custom/daypress")))
    };
    let sides = ["modules-left", "modules-center", "modules-right"];
    let obj = match val.as_array() {
        Some(bars) => bars
            .iter()
            .find(|b| sides.iter().any(|s| has_lamp(b, s)))
            .or_else(|| bars.first())
            .unwrap_or(&val),
        None => &val,
    };
    let contains_daypress = |key: &str| has_lamp(obj, key);
    let position = obj.get("position").and_then(|v| v.as_str()).map(str::to_string);
    let height = obj.get("height").and_then(|v| v.as_u64()).and_then(|h| u32::try_from(h).ok());
    let along = if contains_daypress("modules-left") {
        Some(0.05)
    } else if contains_daypress("modules-center") {
        Some(0.5)
    } else if contains_daypress("modules-right") || obj.get("group/pill-lamps").is_some() {
        Some(0.86)
    } else {
        None
    };
    BarLayout { position, height, along }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_font_and_panel_after_define_colors_and_imports() {
        let t = parse_style(
            r##"/* bar { } */
            @import "mocha.css";
            @define-color bar rgba(40, 42, 46, 0.8);
            @define-color fg #C5C8C6;
            * { font-family: "PragmataPro Liga", monospace; min-height: 0; }
            @keyframes blink { to { color: #ff0000; } }
            window#waybar, tooltip { background: @bar; color: @fg; }
            window#waybar.hidden { background: #ffffff; }
            #a:hover { background: alpha(@fg, 0.2); }"##,
        );
        assert_eq!(t.font.as_deref(), Some("PragmataPro Liga"));
        assert_eq!(t.background.as_deref(), Some("rgba(40, 42, 46, 0.8)"));
        assert_eq!(t.foreground.as_deref(), Some("#C5C8C6"));
        assert_eq!(t.hover.as_deref(), Some("alpha(#C5C8C6, 0.2)"));
    }

    #[test]
    fn resolves_alias_chains_and_drops_loops_and_unknowns() {
        let t = parse_style(
            "@define-color nord0 #2e3440; @define-color bar @nord0;\n\
             @define-color a @b; @define-color b @a; @define-color c @missing;\n\
             window#waybar { background: @bar; color: @a; }",
        );
        assert_eq!(t.colors.get("bar").map(String::as_str), Some("#2e3440"));
        assert_eq!(t.background.as_deref(), Some("#2e3440"));
        assert_eq!(t.foreground, None);
        assert!(["a", "b", "c"].iter().all(|n| !t.colors.contains_key(*n)));
    }

    #[test]
    fn survives_odd_css() {
        for css in
            ["", "}", "{", "a{", "}}a{}", "@define-color", "\"", "\u{e9}:hover{background:@\u{e9}}"]
        {
            parse_style(css);
        }
        assert_eq!(parse_style("window#waybar{background:rgba(1,2").background, None);
        assert_eq!(parse_style("window#waybar{background:rgba(1,2}").background, None);
    }

    #[test]
    fn reads_jsonc_with_block_comments_and_trailing_commas() {
        let l = parse_config(
            r#"/* bars */ [
              { "position": "left", "modules-left": ["clock",] },
              { "position": "bottom", // low
                "height": 40, /* "height": 9, */
                "format": "http://x /* not a comment */ ,]",
                "modules-right": ["custom/daypress",], },
            ]"#,
        );
        assert_eq!(l.position.as_deref(), Some("bottom"));
        assert_eq!(l.height, Some(40));
        assert_eq!(l.along, Some(0.86));
        assert_eq!(parse_config("nope"), BarLayout::default());
    }
}
