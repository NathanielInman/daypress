//! Pure-Rust SVG composition (OKLCH theme grading, optional matte grain/vignette,
//! left-side Species Info Card) and `resvg` rasterization to PNG or RGBA pixels.

use anyhow::{Context, Result, anyhow};
use resvg::{tiny_skia, usvg};
use std::path::Path;
use std::sync::OnceLock;

use crate::almanac::Plate;
use crate::config::Config;
use crate::oklch::{ThemePreset, grade_hex};

static FONT_DB: OnceLock<usvg::fontdb::Database> = OnceLock::new();

fn shared_fontdb() -> &'static usvg::fontdb::Database {
    FONT_DB.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        db
    })
}

pub struct RenderOptions<'a> {
    pub theme: &'a ThemePreset,
    pub embrace: f64,
    pub show_card: bool,
    pub show_matte: bool,
    pub width: u32,
    pub height: u32,
    pub date_label: Option<&'a str>,
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn wrap_two_lines(text: &str, max_chars: usize) -> (String, String) {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return (String::new(), String::new());
    }
    let mut line1 = String::new();
    let mut split_idx = words.len();
    for (idx, word) in words.iter().enumerate() {
        let next_len = if line1.is_empty() { word.len() } else { line1.len() + 1 + word.len() };
        if next_len > max_chars && !line1.is_empty() {
            split_idx = idx;
            break;
        }
        if !line1.is_empty() {
            line1.push(' ');
        }
        line1.push_str(word);
    }
    let mut line2 = words[split_idx..].join(" ");
    if line2.len() > max_chars + 4 {
        let cut = line2
            .char_indices()
            .take_while(|(i, _)| *i <= max_chars)
            .last()
            .map(|(i, _)| i)
            .unwrap_or(max_chars.min(line2.len()));
        line2.truncate(cut);
        line2.push_str("...");
    }
    (line1, line2)
}

fn extract_viewbox_size(svg: &str) -> (u32, u32) {
    if let Some(pos) = svg.find("viewBox=\"") {
        let rest = &svg[pos + 9..];
        if let Some(end) = rest.find('"') {
            let nums: Vec<f64> =
                rest[..end].split_whitespace().filter_map(|p| p.parse().ok()).collect();
            if nums.len() == 4 {
                return (nums[2].round().max(1.0) as u32, nums[3].round().max(1.0) as u32);
            }
        }
    }
    (1376, 768)
}

fn strip_outer_svg_tag(svg: &str) -> &str {
    let start = svg.find('>').map(|i| i + 1).unwrap_or(0);
    let end = svg.rfind("</svg>").unwrap_or(svg.len());
    if start < end { &svg[start..end] } else { svg }
}

/// Apply OKLCH color variables and compose a unified self-contained SVG string.
pub fn compose_svg(raw_plate_svg: &str, plate: &Plate, opts: &RenderOptions<'_>) -> String {
    let bg_hex = opts.theme.bg_hex(&plate.bg_hex);
    let mut graded_svg = raw_plate_svg.replace("var(--bg)", &bg_hex);
    for col in &plate.colors {
        let graded = grade_hex(&col.hex, opts.theme, opts.embrace);
        graded_svg = graded_svg.replace(&format!("var(--{})", col.slot), &graded);
    }
    for extra in 0..16 {
        let needle = format!("var(--c{extra})");
        if graded_svg.contains(&needle) {
            graded_svg = graded_svg.replace(&needle, &bg_hex);
        }
    }

    let (vb_w, vb_h) = extract_viewbox_size(&graded_svg);
    let inner = strip_outer_svg_tag(&graded_svg);
    let is_light = opts.theme.is_light();

    let matte_layer = if opts.show_matte {
        let border_col = if is_light { "#c4a381" } else { "#4c566a" };
        let tick_col = if is_light { "#c95d3e" } else { "#88c0d0" };
        format!(
            r##"  <defs>
    <radialGradient id="daypressVignette" cx="68%" cy="48%" r="76%">
      <stop offset="0%" stop-color="#ffffff" stop-opacity="0.035"/>
      <stop offset="55%" stop-color="#000000" stop-opacity="0"/>
      <stop offset="100%" stop-color="#000000" stop-opacity="0.22"/>
    </radialGradient>
  </defs>
  <rect width="1000" height="562" fill="url(#daypressVignette)"/>
  <rect x="14" y="14" width="972" height="534" rx="4" fill="none" stroke="{border_col}" stroke-opacity="0.45" stroke-width="1"/>
  <path d="M14 34 L14 14 L34 14 M966 14 L986 14 L986 34 M14 528 L14 548 L34 548 M966 548 L986 548 L986 528" fill="none" stroke="{tick_col}" stroke-opacity="0.55" stroke-width="1.3"/>
"##
        )
    } else {
        String::new()
    };

    let card_layer = if opts.show_card {
        let (
            card_bg,
            card_stroke,
            kicker_col,
            title_col,
            sub_col,
            lbl_col,
            note_lbl,
            body_col,
            foot_col,
        ) = if is_light {
            (
                "#f4ede1", "#c4a381", "#c95d3e", "#2e241f", "#7d5a44", "#7d5a44", "#c95d3e",
                "#2e241f", "#7d5a44",
            )
        } else {
            (
                "#2e3440", "#4c566a", "#88c0d0", "#eceff4", "#a3be8c", "#88c0d0", "#ebcb8b",
                "#d8dee9", "#81a1c1",
            )
        };
        let (id1, id2) = wrap_two_lines(&plate.id_key, 38);
        let (n1, n2) = wrap_two_lines(&plate.note, 42);
        let date_str = opts.date_label.unwrap_or("DAILY BOTANICAL");
        let foot = format!(
            "cat: {}  |  theme: {}  |  no. {:03}",
            plate.category.slug(),
            opts.theme.name(),
            plate.number
        );
        format!(
            r##"  <g>
    <rect x="28" y="48" width="328" height="252" rx="8" fill="{card_bg}" fill-opacity="0.90" stroke="{card_stroke}" stroke-width="1.2"/>
    <text x="44" y="72" font-family="PragmataPro Liga, Liberation Mono, monospace" font-size="10.5" font-weight="700" letter-spacing="1.1" fill="{kicker_col}">{}</text>
    <text x="44" y="101" font-family="Liberation Serif, Georgia, serif" font-style="italic" font-size="23" font-weight="700" fill="{title_col}">{}</text>
    <text x="44" y="122" font-family="Liberation Sans, sans-serif" font-size="11.5" font-weight="600" fill="{sub_col}">{} - {}</text>
    <line x1="44" y1="135" x2="340" y2="135" stroke="{card_stroke}" stroke-width="1"/>
    <text x="44" y="156" font-family="Liberation Sans, sans-serif" font-size="11" font-weight="700" fill="{lbl_col}">ID:</text>
    <text x="68" y="156" font-family="Liberation Sans, sans-serif" font-size="11" fill="{body_col}">{}</text>
    <text x="68" y="172" font-family="Liberation Sans, sans-serif" font-size="11" fill="{body_col}">{}</text>
    <text x="44" y="198" font-family="Liberation Sans, sans-serif" font-size="11" font-weight="700" fill="{note_lbl}">Field note:</text>
    <text x="44" y="216" font-family="Liberation Sans, sans-serif" font-size="11" fill="{body_col}">{}</text>
    <text x="44" y="232" font-family="Liberation Sans, sans-serif" font-size="11" fill="{body_col}">{}</text>
    <line x1="44" y1="252" x2="340" y2="252" stroke="{card_stroke}" stroke-opacity="0.55" stroke-width="1"/>
    <text x="44" y="274" font-family="PragmataPro Liga, Liberation Mono, monospace" font-size="10" fill="{foot_col}">{}</text>
  </g>
"##,
            xml_escape(date_str),
            xml_escape(&plate.latin),
            xml_escape(&plate.common),
            xml_escape(&plate.family),
            xml_escape(&id1),
            xml_escape(&id2),
            xml_escape(&n1),
            xml_escape(&n2),
            xml_escape(&foot),
        )
    } else {
        String::new()
    };

    format!(
        r#"<svg width="{w}" height="{h}" viewBox="0 0 1000 562" xmlns="http://www.w3.org/2000/svg">
  <rect width="1000" height="562" fill="{bg_hex}"/>
  <svg x="0" y="0" width="1000" height="562" viewBox="0 0 {vb_w} {vb_h}" preserveAspectRatio="xMidYMid slice">
{inner}
  </svg>
{matte_layer}{card_layer}</svg>
"#,
        w = opts.width,
        h = opts.height,
    )
}

/// Rasterize a composed SVG to a `tiny_skia::Pixmap` (`width x height`).
pub fn rasterize_svg(svg_str: &str, width: u32, height: u32) -> Result<tiny_skia::Pixmap> {
    let mut opt = usvg::Options::default();
    let db = shared_fontdb();
    *opt.fontdb_mut() = db.clone();

    let tree = usvg::Tree::from_data(svg_str.as_bytes(), &opt).context("parsing SVG in usvg")?;
    let mut pixmap = tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| anyhow!("invalid raster target {width}x{height}"))?;

    let tree_size = tree.size();
    let sx = width as f32 / tree_size.width().max(1.0);
    let sy = height as f32 / tree_size.height().max(1.0);
    let transform = tiny_skia::Transform::from_scale(sx, sy);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Ok(pixmap)
}

pub fn render_to_png_bytes(
    raw_plate_svg: &str,
    plate: &Plate,
    opts: &RenderOptions<'_>,
) -> Result<Vec<u8>> {
    let svg = compose_svg(raw_plate_svg, plate, opts);
    let pixmap = rasterize_svg(&svg, opts.width, opts.height)?;
    pixmap.encode_png().context("encoding PNG")
}

/// Render a plate into straight non-premultiplied RGBA bytes (ready for GTK4 `MemoryTexture`).
pub fn render_to_rgba(
    raw_plate_svg: &str,
    plate: &Plate,
    opts: &RenderOptions<'_>,
) -> Result<Vec<u8>> {
    let svg = compose_svg(raw_plate_svg, plate, opts);
    let pixmap = rasterize_svg(&svg, opts.width, opts.height)?;
    let mut rgba = pixmap.take();
    // tiny_skia stores premultiplied RGBA8; un-premultiply cleanly for GTK4 MemoryFormat::R8g8b8a8.
    let (chunks, _) = rgba.as_chunks_mut::<4>();
    for px in chunks {
        let a = px[3];
        if a > 0 && a < 255 {
            let af = a as f32 / 255.0;
            px[0] = ((px[0] as f32 / af).round().min(255.0)) as u8;
            px[1] = ((px[1] as f32 / af).round().min(255.0)) as u8;
            px[2] = ((px[2] as f32 / af).round().min(255.0)) as u8;
        }
    }
    Ok(rgba)
}

pub fn render_to_file(
    raw_plate_svg: &str,
    plate: &Plate,
    opts: &RenderOptions<'_>,
    out_path: &Path,
) -> Result<()> {
    let png = render_to_png_bytes(raw_plate_svg, plate, opts)?;
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = out_path.with_extension("png.tmp");
    std::fs::write(&tmp, png)?;
    std::fs::rename(&tmp, out_path)?;
    Ok(())
}

/// Build `RenderOptions` using config + optional overrides cleanly.
pub fn options_from_config<'a>(
    cfg: &Config,
    theme: &'a ThemePreset,
    width: u32,
    height: u32,
    show_card: bool,
    date_label: Option<&'a str>,
) -> RenderOptions<'a> {
    RenderOptions {
        theme,
        embrace: cfg.nord_embrace,
        show_card,
        show_matte: cfg.show_matte,
        width,
        height,
        date_label,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::almanac::{Category, PlateColor};

    #[test]
    fn renders_species_card_and_valid_png() {
        let plate = Plate {
            id: "test-leaf".into(),
            number: 1,
            latin: "Ginkgo biloba".into(),
            common: "Maidenhair Tree".into(),
            family: "Ginkgoaceae".into(),
            category: Category::Leaf,
            months: vec![11, 12],
            day_slot: Some("12-06".into()),
            tags: vec!["trees".into()],
            id_key: "Bilobed fan leaves & dichotomous veins without a midrib".into(),
            note: "Living fossil holding bright yellow foliage into frost.".into(),
            bg_hex: "#f3f1e9".into(),
            colors: vec![PlateColor { slot: "c0".into(), hex: "#edbd15".into() }],
        };
        let raw_svg = r#"<svg viewBox="0 0 800 450" xmlns="http://www.w3.org/2000/svg"><rect width="800" height="450" fill="var(--bg)"/><circle cx="580" cy="225" r="90" fill="var(--c0)"/></svg>"#;
        let opts = RenderOptions {
            theme: &ThemePreset::Nord,
            embrace: 0.90,
            show_card: true,
            show_matte: true,
            width: 320,
            height: 180,
            date_label: Some("DEC 06 - NO. 001"),
        };
        let bytes = render_to_png_bytes(raw_svg, &plate, &opts).unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        assert!(bytes.len() > 2000);
    }
}
