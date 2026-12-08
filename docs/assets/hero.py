"""Build `docs/assets/hero.svg`: animated Waybar + daypress-board + real OKLCH botanical plates.

Everything above the panel marker is self-contained so
`NathanielInman/dotfiles/docs/bar/apps.py` can import and render `daypress`
directly via `draw_drawer(tab)`.
"""

from pathlib import Path
import math
import re
import sys
import tomllib

FONT = "JetBrains Mono, DejaVu Sans Mono, Menlo, Consolas, monospace"
SERIF = "Georgia, 'Liberation Serif', 'DejaVu Serif', serif"
SANS = "Inter, 'Liberation Sans', 'DejaVu Sans', sans-serif"

BG0, BG1 = "#1d222b", "#141820"
# The drawer's colors are bar-anchor's palette, shared by every drawer.
PANEL, PANEL_LINE = "#1e2024", "#41464e"
WELL, TILE, TILE_LINE, TILE_HOVER = "#15171a", "#2a2d32", "#33373d", "#33373d"
FG, DIM, NAME = "#c5c8c6", "#9ea6b2", "#eceeed"
FROST, GO, AMBER, CORAL, PURPLE, TEAL, RED = (
    "#88c0d0", "#a3be8c", "#ebcb8b", "#d08770", "#b48ead", "#8fbcbb", "#ea858e"
)
PILL, PILL_LINE, PILL_ON = "#1c1f25", "#2d323b", "#2a303a"
# The bar and the wallpaper's own card keep their colors.
BRIGHT, BAR_FG, BAR_DIM = "#eceff4", "#d8dee9", "#616e88"
BAR_PANEL, BAR_LINE = "#242830", "#3b4252"

ALT = (
    "Daypress botanical vector wallpaper engine in Waybar: clicking the leaf "
    "lamp opens the Daypress drawer above the bar across Today, Calendar, and "
    "Catalog, cycles daily traced specimens, switches OKLCH themes from Nord "
    "to Warm Paper, and pins the active plate with an amber bar lamp and tooltip."
)

# ---------------------------------------------------------------- the panel
# Shared coordinates (0, 0 at panel top-left), kept synced with daypress-board.

DRAWER_W, PAD = 404, 14
IW = DRAWER_W - 2 * PAD
BODY_MAX = 556

TABS = ["Today", "Calendar", "Catalog"]
CAT_COLORS = {
    "conifer": FROST,
    "fern": GO,
    "fungi": AMBER,
    "cactus": TEAL,
    "berry": CORAL,
    "leaf": PURPLE,
}

PLATES_DIR = Path(__file__).resolve().parents[2] / "plates"
USE_SYMBOLS = False
PICS = [0]


def _load_almanac():
    data = tomllib.loads((PLATES_DIR / "almanac.toml").read_text(encoding="utf-8"))
    return {p["id"]: p for p in data["plate"]}


ALMANAC = _load_almanac()


def esc(s):
    return str(s).replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def tx(x, y, s, size=12, fill=FG, weight=400, anchor="start", attrs=""):
    attrs = f" {attrs}" if attrs else ""
    return (
        f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" fill="{fill}" '
        f'font-weight="{weight}" text-anchor="{anchor}"{attrs}>{esc(s)}</text>'
    )


def _srgb_to_lin(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def _lin_to_srgb(c):
    c = max(0.0, min(1.0, c))
    return 12.92 * c if c <= 0.0031308 else 1.055 * (c ** (1.0 / 2.4)) - 0.055


def _parse_hex(hex_str):
    s = hex_str.strip().lstrip("#")
    return (int(s[0:2], 16), int(s[2:4], 16), int(s[4:6], 16))


def _hex_to_oklab(hex_str):
    r, g, b = (_srgb_to_lin(v / 255.0) for v in _parse_hex(hex_str))
    l = math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b)
    m = math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b)
    s = math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b)
    return (
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    )


def _oklab_to_hex(ok):
    cap_l, a, b = ok
    l = (cap_l + 0.3963377774 * a + 0.2158037573 * b) ** 3
    m = (cap_l - 0.1055613458 * a - 0.0638541728 * b) ** 3
    s = (cap_l - 0.0894841775 * a - 1.2914855480 * b) ** 3
    r = _lin_to_srgb(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s)
    g = _lin_to_srgb(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s)
    bl = _lin_to_srgb(-0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s)
    return "#{:02x}{:02x}{:02x}".format(
        int(max(0, min(255, round(r * 255.0)))),
        int(max(0, min(255, round(g * 255.0)))),
        int(max(0, min(255, round(bl * 255.0)))),
    )


THEME_BGS = {
    "nord": "#1d222b",
    "nord0": "#2e3440",
    "gruvbox": "#282828",
    "catppuccin": "#1e1e2e",
    "warm-paper": "#f4ede1",
}


def grade_hex(raw_hex, theme, embrace=0.90):
    t = max(0.0, min(1.0, embrace))
    if theme == "raw":
        return raw_hex
    cap_l, a, b = _hex_to_oklab(raw_hex)
    c = math.hypot(a, b)
    h = math.atan2(b, a)

    if theme == "warm-paper":
        warm_shadow = _hex_to_oklab("#3b3028")
        c2 = 0.115 * math.tanh(c / 0.16) if c > 0.001 else c
        a2, b2 = c2 * math.cos(h), c2 * math.sin(h)
        w = max(0.0, min(1.0, (0.52 - cap_l) / 0.40)) * 0.20
        l3 = cap_l + w * (warm_shadow[0] - cap_l)
        a3 = a2 + w * (warm_shadow[1] - a2)
        b3 = b2 + w * (warm_shadow[2] - b2)
        if l3 > 0.91 and c2 < 0.03:
            l3 = 0.89
        return _oklab_to_hex((l3, a3, b3))

    shadow_target = _hex_to_oklab({
        "gruvbox": "#3c3836",
        "catppuccin": "#313244",
    }.get(theme, "#2e3440"))
    snow_l = _hex_to_oklab("#d8dee9")[0]
    bg_l = _hex_to_oklab(THEME_BGS.get(theme, "#1d222b"))[0]
    floor_l = bg_l + 0.08

    c_target = 0.088 * math.tanh(c / 0.145)
    c2 = c + t * (c_target - c)
    a2, b2 = c2 * math.cos(h), c2 * math.sin(h)

    sw = max(0.0, min(1.0, (0.68 - cap_l) / 0.45)) * 0.32 * t
    l3 = cap_l + sw * (shadow_target[0] - cap_l)
    a3 = a2 + sw * (shadow_target[1] - a2)
    b3 = b2 + sw * (shadow_target[2] - b2)

    if l3 < 0.55:
        u = max(0.0, min(1.0, (l3 - 0.15) / 0.40))
        l3 = floor_l + u * (0.55 - floor_l)
    if l3 > snow_l and c2 < 0.03:
        l3 += t * (snow_l - l3)
    return _oklab_to_hex((l3, a3, b3))


def wrap_two_lines(text, max_chars):
    words = text.split()
    if not words:
        return ("", "")
    line1, split_idx = "", len(words)
    for idx, word in enumerate(words):
        next_len = len(word) if not line1 else len(line1) + 1 + len(word)
        if next_len > max_chars and line1:
            split_idx = idx
            break
        line1 = f"{line1} {word}" if line1 else word
    line2 = " ".join(words[split_idx:])
    if len(line2) > max_chars + 4:
        line2 = line2[:max_chars].rstrip() + "..."
    return (line1, line2)


def plate_layers(plate_id, theme="nord", embrace=0.90):
    """Return (bg_hex, viewBox, inner_svg_groups) with OKLCH-graded literal hex fills."""
    plate = ALMANAC[plate_id]
    raw_svg = (PLATES_DIR / f"{plate_id}.svg").read_text(encoding="utf-8")
    bg_hex = THEME_BGS.get(theme, plate["bg_hex"])
    if theme == "raw":
        bg_hex = plate["bg_hex"]

    vb_m = re.search(r'viewBox="([^"]+)"', raw_svg)
    viewbox = vb_m.group(1) if vb_m else "0 0 1376 768"

    svg = raw_svg.replace("var(--bg)", bg_hex)
    for col in plate["colors"]:
        graded = grade_hex(col["hex"], theme, embrace)
        svg = svg.replace(f"var(--{col['slot']})", graded)
    svg = re.sub(r"var\(--c\d+\)", bg_hex, svg)

    # Strip outer <svg>, background <rect>, and compact path whitespace
    start = svg.find(">") + 1
    end = svg.rfind("</svg>")
    inner = svg[start:end] if end > start else svg
    inner = re.sub(r"\s*<style>.*?</style>", "", inner, count=1, flags=re.S)
    inner = re.sub(r'<rect\b[^>]*fill="' + re.escape(bg_hex) + r'"[^>]*/>\s*', "", inner, count=1)
    inner = re.sub(r"\.000000\b", "", inner)
    inner = re.sub(r"\s*\n\s*", " ", inner)
    inner = inner.replace("> <", "><").strip()
    return bg_hex, viewbox, inner


def symbol_id(plate_id, theme):
    return f"dpsym-{plate_id}-{theme}"


def render_wallpaper_scene(plate_id, theme, x, y, w, h, with_card=True, with_matte=True):
    """Compose a 16:9 botanical scene matching `daypress render` at (x, y, w, h)."""
    plate = ALMANAC[plate_id]
    bg_hex = plate["bg_hex"] if theme == "raw" else THEME_BGS.get(theme, "#1d222b")
    is_light = theme == "warm-paper"

    PICS[0] += 1
    uid = PICS[0]
    cid = f"dpsc-{uid}"
    o = [
        f'<clipPath id="{cid}"><rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" rx="{8 if w < 600 else 0}"/></clipPath>',
        f'<g clip-path="url(#{cid})"><g transform="translate({x:.1f},{y:.1f}) scale({w / 1000.0:.5f},{h / 562.0:.5f})">',
        f'<rect width="1000" height="562" fill="{bg_hex}"/>',
    ]

    if USE_SYMBOLS:
        o.append(f'<use href="#{symbol_id(plate_id, theme)}" width="1000" height="562"/>')
    else:
        _, vb, inner = plate_layers(plate_id, theme)
        o.append(f'<svg x="0" y="0" width="1000" height="562" viewBox="{vb}" preserveAspectRatio="xMidYMid slice">{inner}</svg>')

    if with_matte:
        vid = f"dpv-{uid}"
        border_col = "#c4a381" if is_light else "#4c566a"
        tick_col = "#c95d3e" if is_light else FROST
        top_op = "0.04" if is_light else "0.035"
        edge_op = "0.14" if is_light else "0.22"
        edge_col = "#8c7056" if is_light else "#000000"
        o.append(
            f'<defs><radialGradient id="{vid}" cx="68%" cy="48%" r="76%">'
            f'<stop offset="0%" stop-color="#ffffff" stop-opacity="{top_op}"/>'
            f'<stop offset="55%" stop-color="{edge_col}" stop-opacity="0"/>'
            f'<stop offset="100%" stop-color="{edge_col}" stop-opacity="{edge_op}"/>'
            f'</radialGradient></defs>'
            f'<rect width="1000" height="562" fill="url(#{vid})"/>'
            f'<rect x="14" y="14" width="972" height="534" rx="4" fill="none" stroke="{border_col}" stroke-opacity="0.45" stroke-width="1"/>'
            f'<path d="M14 34 L14 14 L34 14 M966 14 L986 14 L986 34 M14 528 L14 548 L34 548 M966 548 L986 548 L986 528" fill="none" stroke="{tick_col}" stroke-opacity="0.55" stroke-width="1.3"/>'
        )

    if with_card:
        if is_light:
            cbg, cstr, kcol, tcol, scol, lcol, ncol, bcol, fcol = (
                "#f4ede1", "#c4a381", "#c95d3e", "#2e241f", "#7d5a44", "#7d5a44", "#c95d3e", "#2e241f", "#7d5a44"
            )
        else:
            cbg, cstr, kcol, tcol, scol, lcol, ncol, bcol, fcol = (
                "#2e3440", "#4c566a", FROST, BRIGHT, GO, FROST, AMBER, "#d8dee9", "#81a1c1"
            )
        id1, id2 = wrap_two_lines(plate["id_key"], 38)
        n1, n2 = wrap_two_lines(plate["note"], 42)
        foot = f'cat: {plate["category"]}  |  theme: {theme}  |  no. {plate["number"]:03d}'
        o.append(
            f'<g>'
            f'<rect x="28" y="48" width="328" height="252" rx="8" fill="{cbg}" fill-opacity="0.90" stroke="{cstr}" stroke-width="1.2"/>'
            f'<text x="44" y="72" font-family="{FONT}" font-size="10.5" font-weight="700" letter-spacing="1.1" fill="{kcol}">DAYPRESS - NO. {plate["number"]:03d}</text>'
            f'<text x="44" y="101" font-family="{SERIF}" font-style="italic" font-size="23" font-weight="700" fill="{tcol}">{esc(plate["latin"])}</text>'
            f'<text x="44" y="122" font-family="{SANS}" font-size="11.5" font-weight="600" fill="{scol}">{esc(plate["common"])} - {esc(plate["family"])}</text>'
            f'<line x1="44" y1="135" x2="340" y2="135" stroke="{cstr}" stroke-width="1"/>'
            f'<text x="44" y="156" font-family="{SANS}" font-size="11" font-weight="700" fill="{lcol}">ID:</text>'
            f'<text x="68" y="156" font-family="{SANS}" font-size="11" fill="{bcol}">{esc(id1)}</text>'
            f'<text x="68" y="172" font-family="{SANS}" font-size="11" fill="{bcol}">{esc(id2)}</text>'
            f'<text x="44" y="198" font-family="{SANS}" font-size="11" font-weight="700" fill="{ncol}">Field note:</text>'
            f'<text x="44" y="216" font-family="{SANS}" font-size="11" fill="{bcol}">{esc(n1)}</text>'
            f'<text x="44" y="232" font-family="{SANS}" font-size="11" fill="{bcol}">{esc(n2)}</text>'
            f'<line x1="44" y1="252" x2="340" y2="252" stroke="{cstr}" stroke-opacity="0.55" stroke-width="1"/>'
            f'<text x="44" y="274" font-family="{FONT}" font-size="10" fill="{fcol}">{esc(foot)}</text>'
            f'</g>'
        )

    o.append("</g></g>")
    return "".join(o)


def g_leaf(cx, cy, c, s=1.0):
    """Compact botanical leaf silhouette matching Nerd Font nf-md-leaf."""
    return (
        f'<path d="M{cx - 5.2 * s:.1f},{cy + 4.8 * s:.1f} '
        f'C{cx - 6.0 * s:.1f},{cy - 2.4 * s:.1f} {cx - 0.8 * s:.1f},{cy - 6.2 * s:.1f} {cx + 6.0 * s:.1f},{cy - 6.0 * s:.1f} '
        f'C{cx + 5.6 * s:.1f},{cy + 1.0 * s:.1f} {cx + 1.4 * s:.1f},{cy + 5.6 * s:.1f} {cx - 5.2 * s:.1f},{cy + 4.8 * s:.1f} Z" fill="{c}"/>'
        f'<path d="M{cx - 6.5 * s:.1f},{cy + 6.2 * s:.1f} L{cx + 1.5 * s:.1f},{cy - 1.6 * s:.1f}" '
        f'stroke="{WELL}" stroke-width="{1.2 * s:.2f}" stroke-linecap="round"/>'
    )


def g_cat(cat, cx, cy, size=12.0):
    """Vector silhouette per botanical category matching daypress-board/src/icons.rs."""
    c = CAT_COLORS.get(cat, FROST)
    s = size / 16.0
    if cat == "conifer":
        return (
            f'<polygon points="{cx},{cy - 6.5 * s:.1f} {cx + 3.6 * s:.1f},{cy - 1.8 * s:.1f} '
            f'{cx + 1.6 * s:.1f},{cy - 1.8 * s:.1f} {cx + 5.2 * s:.1f},{cy + 3.4 * s:.1f} '
            f'{cx - 5.2 * s:.1f},{cy + 3.4 * s:.1f} {cx - 1.6 * s:.1f},{cy - 1.8 * s:.1f} '
            f'{cx - 3.6 * s:.1f},{cy - 1.8 * s:.1f}" fill="{c}"/>'
            f'<rect x="{cx - 0.9 * s:.1f}" y="{cy + 3.3 * s:.1f}" width="{1.8 * s:.1f}" height="{3.0 * s:.1f}" fill="{c}"/>'
        )
    if cat == "fern":
        ribs = "".join(
            f'<line x1="{cx + ox * s:.1f}" y1="{cy + oy * s:.1f}" x2="{cx + (ox - 2.3) * s:.1f}" y2="{cy + (oy - 0.9) * s:.1f}" stroke="{c}" stroke-width="{1.2 * s:.2f}" stroke-linecap="round"/>'
            f'<line x1="{cx + ox * s:.1f}" y1="{cy + oy * s:.1f}" x2="{cx + (ox + 2.5) * s:.1f}" y2="{cy + (oy - 0.4) * s:.1f}" stroke="{c}" stroke-width="{1.2 * s:.2f}" stroke-linecap="round"/>'
            for ox, oy in [(-2.6, 3.6), (-1.4, 1.0), (0.0, -1.5), (1.8, -3.7)]
        )
        return (
            f'<path d="M{cx - 3.8 * s:.1f},{cy + 6.2 * s:.1f} Q{cx - 2.2 * s:.1f},{cy:.1f} {cx + 4.2 * s:.1f},{cy - 6.0 * s:.1f}" '
            f'fill="none" stroke="{c}" stroke-width="{1.3 * s:.2f}" stroke-linecap="round"/>{ribs}'
        )
    if cat == "fungi":
        return (
            f'<path d="M{cx - 5.8 * s:.1f},{cy + 0.2 * s:.1f} C{cx - 5.8 * s:.1f},{cy - 4.8 * s:.1f} {cx + 5.8 * s:.1f},{cy - 4.8 * s:.1f} {cx + 5.8 * s:.1f},{cy + 0.2 * s:.1f} Z" fill="{c}"/>'
            f'<rect x="{cx - 1.5 * s:.1f}" y="{cy + 0.4 * s:.1f}" width="{3.0 * s:.1f}" height="{5.6 * s:.1f}" rx="{1.1 * s:.1f}" fill="{c}" fill-opacity=".85"/>'
        )
    if cat == "cactus":
        return (
            f'<path d="M{cx:.1f},{cy + 6.2 * s:.1f} V{cy - 5.4 * s:.1f} '
            f'M{cx:.1f},{cy + 1.5 * s:.1f} H{cx - 3.8 * s:.1f} V{cy - 2.6 * s:.1f} '
            f'M{cx:.1f},{cy - 0.8 * s:.1f} H{cx + 3.8 * s:.1f} V{cy - 4.1 * s:.1f}" '
            f'fill="none" stroke="{c}" stroke-width="{1.8 * s:.2f}" stroke-linecap="round" stroke-linejoin="round"/>'
        )
    if cat == "berry":
        dots = "".join(
            f'<circle cx="{cx + bx * s:.1f}" cy="{cy + by * s:.1f}" r="{1.6 * s:.1f}" fill="{c}"/>'
            for bx, by in [(3.6, -2.8), (1.4, 1.8), (-1.5, 4.6)]
        )
        return (
            f'<path d="M{cx - 4.8 * s:.1f},{cy + 4.8 * s:.1f} Q{cx:.1f},{cy:.1f} {cx + 4.8 * s:.1f},{cy - 5.2 * s:.1f}" '
            f'fill="none" stroke="{c}" stroke-width="{1.2 * s:.2f}" stroke-linecap="round"/>{dots}'
        )
    return g_leaf(cx, cy, c, s * 0.9)


def _card(o, y, h):
    o.append(f'<rect x="{PAD}" y="{y}" width="{IW}" height="{h}" rx="11" fill="{TILE}" stroke="{TILE_LINE}"/>')


def _button(o, spots, name, x, y, w, text, active=False, danger=False):
    fill = "none"
    stroke = FROST if active else PANEL_LINE
    fg = RED if danger else (FROST if active else FG)
    o.append(f'<rect x="{x:.1f}" y="{y}" width="{w:.1f}" height="24" rx="7" fill="{fill}" stroke="{stroke}"/>')
    o.append(tx(x + w / 2, y + 16, text, 11, fg, 400, "middle"))
    if name:
        spots[name] = (x, y, w, 24)


def _fit(text, max_chars):
    return text if len(text) <= max_chars else text[: max_chars - 3].rstrip() + "..."


def _today(o, spots, y, plate_id, theme, pinned):
    plate = ALMANAC[plate_id]
    pw = IW
    ph = round(pw * 9.0 / 16.0)
    o.append(f'<rect x="{PAD - 1}" y="{y - 1}" width="{pw + 2}" height="{ph + 2}" rx="9" fill="{WELL}" stroke="{PANEL_LINE}"/>')
    o.append(render_wallpaper_scene(plate_id, theme, PAD, y, pw, ph, with_card=True, with_matte=True))
    y += ph + 10

    id1, id2 = wrap_two_lines(plate["id_key"], 52)
    n1, n2 = wrap_two_lines(plate["note"], 54)
    card_h = 122 if (id2 or n2) else 108
    _card(o, y, card_h)
    mx = PAD + 12
    o.append(f'<text x="{mx}" y="{y + 24}" font-family="{SERIF}" font-style="italic" font-size="16" font-weight="700" fill="{NAME}">{esc(plate["latin"])}</text>')
    o.append(tx(mx, y + 40, f'{plate["common"]} - {plate["family"]}', 11, GO, 600))
    cat = plate["category"]
    clbl = {"conifer": "Conifer", "fern": "Fern", "fungi": "Fungi", "cactus": "Cactus", "berry": "Berry", "leaf": "Leaf"}[cat]
    bw_c = 76 if cat == "conifer" else 68
    bx = PAD + IW - bw_c - 12
    o.append(f'<rect x="{bx}" y="{y + 10}" width="{bw_c}" height="20" rx="5" fill="none" stroke="{PANEL_LINE}"/>')
    o.append(g_cat(cat, bx + 12, y + 20, 11))
    o.append(tx(bx + 22, y + 23.5, clbl, 10.5, DIM))
    o.append(tx(mx, y + 57, "IDENTIFICATION", 9.5, FROST, 700, attrs='letter-spacing="0.8"'))
    o.append(tx(mx, y + 71, id1, 10.5, DIM))
    ny = y + 89
    if id2:
        o.append(tx(mx, y + 84, id2, 10.5, DIM))
        ny = y + 100
    o.append(tx(mx, ny, "FIELD NOTE", 9.5, FROST, 700, attrs='letter-spacing="0.8"'))
    o.append(tx(mx, ny + 14, n1, 10.5, DIM))
    if n2:
        o.append(tx(mx, ny + 27, n2, 10.5, DIM))
    y += card_h + 10

    bw = (IW - 18) / 4
    _button(o, spots, "today:next", PAD, y, bw, "Next")
    _button(o, spots, "today:pin", PAD + bw + 6, y, bw, "Unpin" if pinned else "Pin", active=pinned)
    _button(o, spots, "today:card", PAD + 2 * (bw + 6), y, bw, "Card On", active=True)
    _button(o, spots, "today:flag", PAD + 3 * (bw + 6), y, bw, "Flag", danger=True)
    y += 32

    o.append(tx(PAD, y + 9, "THEME PRESET", 10, DIM, 400, attrs='letter-spacing="1.5"'))
    y += 16
    themes = [
        ("nord", "Nord"),
        ("nord0", "Nord 0"),
        ("gruvbox", "Gruvbox"),
        ("catppuccin", "Mocha"),
        ("warm-paper", "Paper"),
        ("raw", "Raw"),
    ]
    tw = (IW - 20) / 6
    for i, (slug, name) in enumerate(themes):
        tx0 = PAD + i * (tw + 4)
        on = slug == theme
        o.append(f'<rect x="{tx0:.1f}" y="{y}" width="{tw:.1f}" height="21" rx="10.5" fill="{TILE_HOVER if on else TILE}" stroke="{FROST if on else "none"}"/>')
        o.append(tx(tx0 + tw / 2, y + 14, name, 10, FG if on else DIM, 600, "middle"))
        if slug == "warm-paper":
            spots["today:theme:paper"] = (tx0, y, tw, 21)
        spots[f"today:theme:{slug}"] = (tx0, y, tw, 21)
    return y + 24


MONTHS = [
    ("Jan", 24, ["conifer", "fungi", "fern"]),
    ("Feb", 7, ["leaf", "fern", "fungi"]),
    ("Mar", 4, ["fern", "leaf", "berry"]),
    ("Apr", 1, ["leaf", "fern", "conifer"]),
    ("May", 2, ["leaf", "berry", "fern"]),
    ("Jun", 3, ["leaf", "cactus", "fern"]),
    ("Jul", 4, ["cactus", "leaf", "fern"]),
    ("Aug", 3, ["leaf", "cactus", "berry"]),
    ("Sep", 0, ["berry", "leaf", "fungi"]),
    ("Oct", 4, ["fungi", "leaf", "fern"]),
    ("Nov", 23, ["leaf", "fungi", "fern"]),
    ("Dec", 31, ["conifer", "fern", "fungi", "berry"]),
]


def _calendar(o, spots, y):
    mw = (IW - 18) / 4
    mh = 40
    for idx, (mname, cnt, cats) in enumerate(MONTHS):
        col, row = idx % 4, idx // 4
        mx = PAD + col * (mw + 6)
        my = y + row * (mh + 5)
        active = idx == 11
        o.append(f'<rect x="{mx:.1f}" y="{my:.1f}" width="{mw:.1f}" height="{mh}" rx="8" fill="{TILE}" stroke="{FROST if active else "none"}"/>')
        o.append(tx(mx + 8, my + 14, mname, 11, FG, 700))
        o.append(tx(mx + mw - 8, my + 14, str(cnt), 10, DIM, 400, "end"))
        for ci, c in enumerate(cats):
            o.append(g_cat(c, mx + 14 + ci * 15, my + 29, 11.5))
    y += 3 * (mh + 5) + 6

    o.append(tx(PAD, y + 10, "DECEMBER 2026 - Evergreens & Solstice", 10, DIM, 400, attrs='letter-spacing="1.5"'))
    y += 17
    dw = (IW - 24) / 7
    for i, hd in enumerate(["S", "M", "T", "W", "T", "F", "S"]):
        o.append(tx(PAD + i * (dw + 4) + dw / 2, y + 10, hd, 10, DIM, 700, "middle"))
    y += 15

    day_cats = [
        "conifer", "fungi", "fern", "conifer", "berry", "leaf", "cactus",
        "fungi", "fern", "conifer", "berry", "conifer", "fern", "conifer",
        "fungi", "cactus", "conifer", "fern", "berry", "conifer", "conifer",
        "fungi", "fern", "berry", "conifer", "cactus", "leaf", "fern",
        "fungi", "conifer", "leaf",
    ]
    for day in range(1, 32):
        cell = 2 + (day - 1)
        c, r = cell % 7, cell // 7
        dx = PAD + c * (dw + 4)
        dy = y + r * 28
        sel = day == 22
        today = day == 2
        stroke = FROST if sel else (GO if today else "none")
        fill = TILE
        o.append(f'<rect x="{dx:.1f}" y="{dy:.1f}" width="{dw:.1f}" height="24" rx="6" fill="{fill}" stroke="{stroke}"/>')
        o.append(tx(dx + dw / 2, dy + 12, str(day), 10, FG, 600, "middle"))
        o.append(f'<circle cx="{dx + dw / 2:.1f}" cy="{dy + 19:.1f}" r="2.1" fill="{CAT_COLORS[day_cats[day - 1]]}"/>')
    y += 5 * 28 + 8

    _card(o, y, 80)
    o.append(render_wallpaper_scene("sarcoscypha-coccinea", "nord", PAD + 8, y + 7, 118, 66, with_card=False, with_matte=True))
    o.append(tx(PAD + 136, y + 20, "Dec 22 - Plate #022", 10, FROST, 700))
    o.append(tx(PAD + 136, y + 36, "Sarcoscypha coccinea", 11.5, GO, 600))
    o.append(tx(PAD + 136, y + 50, "Scarlet Elf Cup", 10.5, DIM))
    _button(o, spots, "calendar:apply", PAD + 136, y + 56, 86, "Apply Today")
    _button(o, spots, "calendar:pin", PAD + 228, y + 56, 52, "Pin")
    return y + 82


def _catalog(o, spots, y):
    o.append(tx(PAD, y + 9, "REPRESENTATION BIAS", 10, DIM, 400, attrs='letter-spacing="1.5"'))
    y += 16
    bw = (IW - 6) / 2
    cats = [("conifer", "Conifer"), ("fern", "Fern"), ("fungi", "Fungi"), ("cactus", "Cactus"), ("berry", "Berry"), ("leaf", "Leaf")]
    for idx, (slug, lbl) in enumerate(cats):
        bx = PAD + (idx % 2) * (bw + 6)
        by = y + (idx // 2) * 32
        o.append(f'<rect x="{bx:.1f}" y="{by}" width="{bw:.1f}" height="27" rx="8" fill="{WELL}" stroke="{TILE_LINE}"/>')
        o.append(g_cat(slug, bx + 12, by + 13.5, 11))
        o.append(tx(bx + 23, by + 17.5, lbl, 10.5, FG))
        for wi, wlbl in enumerate(["0x", "1x", "2x"]):
            sx = bx + bw - 82 + wi * 26
            on = wi == 1
            o.append(f'<rect x="{sx:.1f}" y="{by + 4.5}" width="23" height="18" rx="5" fill="{TILE_HOVER if on else TILE}" stroke="{FROST if on else "none"}"/>')
            o.append(tx(sx + 11.5, by + 16.5, wlbl, 9.5, FG if on else DIM, 700, "middle"))
    y += 102

    fx = PAD
    for i, pill in enumerate(["All", "Conifer", "Fern", "Fungi", "Cactus"]):
        pw = len(pill) * 6.5 + 18
        on = i == 0
        o.append(f'<rect x="{fx:.1f}" y="{y}" width="{pw:.1f}" height="20" rx="10" fill="{TILE_HOVER if on else TILE}" stroke="{FROST if on else "none"}"/>')
        o.append(tx(fx + pw / 2, y + 13.5, pill, 10.5, FG if on else DIM, 600, "middle"))
        fx += pw + 5
    y += 28

    o.append(tx(PAD, y + 9, "PLATES (1-16 OF 33)", 10, DIM, 400, attrs='letter-spacing="1.5"'))
    for px, glyph, tint in [(PAD + IW - 46, "\u2039", DIM), (PAD + IW - 20, "\u203a", FG)]:
        o.append(f'<rect x="{px:.1f}" y="{y - 4}" width="20" height="17" rx="8.5" fill="{TILE}" stroke="none"/>')
        o.append(tx(px + 10, y + 8.5, glyph, 11, tint, 600, "middle"))
    y += 16
    cw = (IW - 8) / 2
    items = [
        ("taxus-baccata", "Taxus baccata", "#001 English Yew", "conifer", True),
        ("amanita-muscaria", "Amanita muscaria", "#002 Fly Agaric", "fungi", False),
        ("opuntia-engelmannii", "Opuntia engelmannii", "#007 Prickly Pear", "cactus", False),
        ("sarcoscypha-coccinea", "Sarcoscypha coccinea", "#022 Scarlet Elf Cup", "fungi", False),
    ]
    for idx, (sp, lat, com, cat, cur) in enumerate(items):
        cx = PAD + (idx % 2) * (cw + 8)
        cy = y + (idx // 2) * 136
        o.append(f'<rect x="{cx:.1f}" y="{cy}" width="{cw:.1f}" height="128" rx="9" fill="{TILE}" stroke="{GO if cur else "none"}"/>')
        o.append(render_wallpaper_scene(sp, "nord", cx + 6, cy + 6, cw - 12, 82, with_card=False, with_matte=True))
        o.append(tx(cx + 8, cy + 103, _fit(lat, 20), 10.5, GO, 600))
        o.append(g_cat(cat, cx + 14, cy + 117, 10.5))
        o.append(tx(cx + 24, cy + 120, _fit(com, 19), 9.5, DIM))
    return y + 266


def draw_drawer(tab, plate_id="amanita-muscaria", theme="nord", pinned=False):
    """Draw Daypress drawer on `tab` ('Today', 'Calendar', or 'Catalog')."""
    o, spots = [], {}
    y = 56
    tw = (IW - 12) / 3
    for i, name in enumerate(TABS):
        x = PAD + i * (tw + 6)
        on = name == tab
        o.append(
            f'<rect x="{x:.1f}" y="{y}" width="{tw:.1f}" height="24" rx="8" '
            f'fill="{TILE_HOVER if on else "none"}"/>'
        )
        o.append(tx(x + tw / 2, y + 16, name, 11.5, FG if on else DIM, 600, "middle"))
        spots[f"tab:{name.lower()}"] = (x, y, tw, 24)

    body_at = len(o)
    if tab == "Today":
        end = _today(o, spots, 90, plate_id, theme, pinned)
    elif tab == "Calendar":
        end = _calendar(o, spots, 90)
    else:
        end = _catalog(o, spots, 90)

    if end > BODY_MAX:
        PICS[0] += 1
        cid = f"dpclip-{tab.lower()}-{PICS[0]}"
        o.insert(body_at, f'<clipPath id="{cid}"><rect x="0" y="88" width="{DRAWER_W}" height="{BODY_MAX - 88}"/></clipPath><g clip-path="url(#{cid})">')
        o.append("</g>")
        end = BODY_MAX

    foot = end + 24
    o.append(f'<line x1="{PAD}" y1="{foot - 15}" x2="{PAD + IW}" y2="{foot - 15}" stroke="{PANEL_LINE}"/>')
    o.append(tx(PAD + 4, foot, "1-3 tabs \u00b7 n next \u00b7 p pin \u00b7 f flag \u00b7 c card \u00b7 Esc close", 10.5, DIM))
    h = foot + 12

    plate = ALMANAC[plate_id]
    chip_c = AMBER if pinned else GO
    chip_txt = "pinned" if pinned else "active"
    sub_txt = _fit(f'{plate["latin"]} ({theme})', 30)
    head = [
        f'<rect width="{DRAWER_W}" height="{h}" rx="16" fill="{PANEL}" stroke="{PANEL_LINE}" filter="url(#shadow)"/>',
        g_leaf(PAD + 8, 27, chip_c, 0.95),
        tx(PAD + 26, 24, "DAYPRESS", 12, NAME, 700, attrs='letter-spacing="2"'),
        tx(PAD + 26, 39, sub_txt, 11, DIM),
        f'<rect x="{PAD + IW - 58}" y="17" width="58" height="19" rx="9.5" fill="{chip_c}" fill-opacity=".14"/>',
        tx(PAD + IW - 29, 30, chip_txt, 10, chip_c, 700, "middle"),
    ]
    return "".join(head + o), h, spots


def center(spot):
    x, y, w, h = spot
    return (x + w / 2, y + h / 2)


# ---- end of the panel ----
# Everything above this line is self-contained for dot-files (`docs/bar/apps.py`).

W, H, T = 1280, 720, 20.0
OPEN = 1.10
CLICK_LAMP = 1.00
CLICK_NEXT = 3.60
CLICK_CAL = 6.20
CLICK_CAT = 9.00
CLICK_TODAY = 11.60
CLICK_PAPER = 12.80
CLICK_PIN = 15.20
CLICK_OUT = 17.00
CLOSED = 17.45
TIP_ON = 17.65
TIP_OFF = 19.35
LAG = 0.10

STILL_T = None
STILL_OUT = None
if __name__ == "__main__" and len(sys.argv) >= 4 and sys.argv[1] == "--still":
    STILL_T = float(sys.argv[2])
    STILL_OUT = Path(sys.argv[3])

USE_SYMBOLS = True
out, kfs = [], []


def add(s):
    out.append(s)


def pct(sec):
    return f"{max(0.0, min(100.0, sec / T * 100)):.2f}%"


def _eval_scalar(pts, t):
    if t <= pts[0][0]:
        return float(pts[0][1])
    for i in range(1, len(pts)):
        t0, v0 = pts[i - 1]
        t1, v1 = pts[i]
        if t <= t1:
            if t1 == t0:
                return float(v1)
            u = (t - t0) / (t1 - t0)
            return float(v0) + u * (float(v1) - float(v0))
    return float(pts[-1][1])


def _eval_str(pts, t):
    best = pts[0][1]
    for pt_t, val in pts:
        if t >= pt_t:
            best = val
    return best


def frames(pts):
    name = f"k{len(kfs)}"
    rows = " ".join(f"{pct(t)} {{ {d}; }}" for t, d in pts)
    kfs.append(f"@keyframes {name} {{ {rows} }}")
    return name


def anim(prop, pts):
    return frames([(t, f"{prop}: {v}") for t, v in pts])


def _fade_pts(spans, ramp=0.16, out_ramp=None):
    out_ramp = ramp if out_ramp is None else out_ramp
    pts = []
    for s, e in spans:
        if s <= 0:
            pts.append((0, 1))
        else:
            if not pts:
                pts.append((0, 0))
            pts += [(s, 0), (s + ramp, 1)]
        if e >= T:
            pts.append((T, 1))
        else:
            pts += [(e, 1), (e + out_ramp, 0)]
    if pts[-1][0] < T:
        pts.append((T, 0))
    return pts


def fade(spans, ramp=0.16, out_ramp=None):
    pts = _fade_pts(spans, ramp, out_ramp)
    if STILL_T is not None:
        return ("", _eval_scalar(pts, STILL_T))
    return (anim("opacity", pts), None)


def group(spec, shown=True, extra=""):
    kname, val = spec
    if STILL_T is not None:
        op = val if val is not None else (1 if shown else 0)
        ex = f' style="{extra}"' if extra else ""
        add(f'<g opacity="{op:.3f}"{ex}>')
    else:
        add(f'<g class="a" style="animation-name:{kname};{extra}" opacity="{1 if shown else 0}">')


def press_style(t):
    pts = [(0, 0), (t - 0.01, 0), (t, 1), (t + 0.3, 0), (T, 0)]
    if STILL_T is not None:
        return f'opacity="{_eval_scalar(pts, STILL_T):.3f}"'
    return f'class="a" style="animation-name:{anim("opacity", pts)}" opacity="0"'


def song_defs():
    lanterns = ""
    for x, y, s in [(26, 40, 1.0), (54, 28, 1.25), (78, 46, 0.85)]:
        lanterns += (
            f'<line x1="{x}" y1="0" x2="{x}" y2="{y - 9 * s:.1f}" stroke="#2e2235" stroke-width="1.2"/>'
            f'<circle cx="{x}" cy="{y}" r="{18 * s:.1f}" fill="url(#glow)"/>'
            f'<rect x="{x - 6 * s:.1f}" y="{y - 9 * s:.1f}" width="{12 * s:.1f}" height="{18 * s:.1f}" rx="{5 * s:.1f}" fill="{AMBER}"/>'
        )
    return (
        '<linearGradient id="dusk" x1="0" y1="0" x2="0" y2="1">'
        '<stop offset="0" stop-color="#3b2b4a"/><stop offset=".7" stop-color="#b8706a"/><stop offset="1" stop-color="#d08770"/></linearGradient>'
        '<radialGradient id="glow"><stop offset="0" stop-color="#ebcb8b" stop-opacity=".55"/><stop offset="1" stop-color="#ebcb8b" stop-opacity="0"/></radialGradient>'
        '<clipPath id="art"><rect width="100" height="100" rx="7"/></clipPath>'
        f'<symbol id="song" viewBox="0 0 100 100"><g clip-path="url(#art)"><rect width="100" height="100" fill="url(#dusk)"/>{lanterns}'
        '<path d="M0,74 Q22,64 44,72 T100,68 V100 H0 Z" fill="#2e2235"/></g></symbol>'
    )


def g_bell(cx, cy, c):
    return (
        f'<path d="M{cx - 5.5},{cy + 3.5} L{cx - 5.5},{cy - 1} Q{cx - 5.5},{cy - 6.5} {cx},{cy - 6.5} '
        f'Q{cx + 5.5},{cy - 6.5} {cx + 5.5},{cy - 1} L{cx + 5.5},{cy + 3.5} L{cx + 7},{cy + 5} L{cx - 7},{cy + 5} Z" fill="{c}"/>'
        f'<circle cx="{cx}" cy="{cy + 7}" r="1.8" fill="{c}"/>'
    )


def g_speaker(cx, cy, c):
    return (
        f'<path d="M{cx - 7},{cy - 2.5} L{cx - 4},{cy - 2.5} L{cx},{cy - 6} L{cx},{cy + 6} L{cx - 4},{cy + 2.5} L{cx - 7},{cy + 2.5} Z" fill="{c}"/>'
        f'<path d="M{cx + 3},{cy - 3} Q{cx + 5.5},{cy} {cx + 3},{cy + 3} M{cx + 5.5},{cy - 5.5} Q{cx + 10},{cy} {cx + 5.5},{cy + 5.5}" fill="none" stroke="{c}" stroke-width="1.5" stroke-linecap="round"/>'
    )


def plate_symbol_defs():
    specs = [
        ("amanita-muscaria", "nord"),
        ("taxus-baccata", "nord"),
        ("taxus-baccata", "warm-paper"),
        ("opuntia-engelmannii", "nord"),
        ("sarcoscypha-coccinea", "nord"),
    ]
    out_s = []
    for pid, th in specs:
        _, vb, inner = plate_layers(pid, th)
        out_s.append(f'<symbol id="{symbol_id(pid, th)}" viewBox="{vb}" preserveAspectRatio="xMidYMid slice">{inner}</symbol>')
    return "".join(out_s)


css = f"""
text {{ white-space: pre; }}
.a {{ animation-duration: {T}s; animation-iteration-count: infinite; animation-timing-function: linear; animation-fill-mode: both; }}
@media (prefers-reduced-motion: reduce) {{
  .a {{ animation: none !important; }}
  #cursor, .ripple {{ display: none; }}
}}
"""

add(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}" font-family="{FONT}" xml:space="preserve" role="img" aria-label="{esc(ALT)}">')
STYLE_AT = len(out)
add("")
add(f"""<defs>
<filter id="shadow" x="-20%" y="-20%" width="140%" height="150%"><feDropShadow dx="0" dy="18" stdDeviation="22" flood-color="#000" flood-opacity=".62"/></filter>
<clipPath id="screen"><rect width="{W}" height="{H}" rx="18"/></clipPath>
{song_defs()}
{plate_symbol_defs()}
</defs>""")
add('<g clip-path="url(#screen)">')

# ---------------------------------------------------------------- desktop wallpapers
group(fade([(0, CLICK_NEXT + LAG), (19.35, T)], 0.35), shown=True)
add(render_wallpaper_scene("amanita-muscaria", "nord", 0, 0, W, H, with_card=True, with_matte=True))
add("</g>")

group(fade([(CLICK_NEXT + LAG, CLICK_PAPER + LAG)], 0.35), shown=False)
add(render_wallpaper_scene("taxus-baccata", "nord", 0, 0, W, H, with_card=True, with_matte=True))
add("</g>")

group(fade([(CLICK_PAPER + LAG, 19.35)], 0.35), shown=False)
add(render_wallpaper_scene("taxus-baccata", "warm-paper", 0, 0, W, H, with_card=True, with_matte=True))
add("</g>")

# ---------------------------------------------------------------- floating bottom bar
BAR_H, BAR_SIZE = 32, 12
BAR_Y = H - BAR_H - 8
CY = BAR_Y + BAR_H / 2
MID = CY + BAR_SIZE * 0.36
CW = 7.2
GW = 11


def pill(x, w, fill=PILL):
    add(f'<rect x="{x:.1f}" y="{BAR_Y + 0.5}" width="{w:.1f}" height="{BAR_H - 1}" rx="10" fill="{fill}" fill-opacity=".93" stroke="{PILL_LINE}"/>')


# Left pills: Workspaces + window title
x = 8
ws = [("1", True), ("2", False), ("3", False)]
ws_w = 4 + len(ws) * (8 + CW + 8 + 2) + 4
pill(x, ws_w)
bx = x + 4
for num, active in ws:
    w = 8 + CW + 8
    bx += 1
    if active:
        add(f'<rect x="{bx:.1f}" y="{BAR_Y + 4}" width="{w:.1f}" height="{BAR_H - 8}" rx="7" fill="{PILL_ON}"/>')
    add(tx(bx + 8, MID, num, BAR_SIZE, BRIGHT if active else BAR_FG, attrs='fill-opacity=".75"'))
    bx += w + 1
x += ws_w + 6
TITLE = "zsh \u00b7 daypress"
title_w = 12 + len(TITLE) * CW + 12
pill(x, title_w)
add(tx(x + 12, MID, TITLE, BAR_SIZE, BRIGHT))
LEFT_END = x + title_w

# Right pills: tray, clock, desk, audio, lamps (with Daypress leaf), media pill
x = W - 8
tray_w = 10 + 3 * 14 + 2 * 8 + 10
x -= tray_w
pill(x, tray_w)
for k, c in enumerate(["#81a1c1", PURPLE, "#5e81ac"]):
    add(f'<rect x="{x + 10 + k * 22}" y="{CY - 7}" width="14" height="14" rx="4" fill="{c}" fill-opacity=".8"/>')

CLOCK_STR = "Wed Dec 02  08:14"
clock_w = 12 + len(CLOCK_STR) * CW + 12
x -= 6 + clock_w
pill(x, clock_w)
add(tx(x + 12, MID, CLOCK_STR, BAR_SIZE, PURPLE))

desk_w = 4 + (16 + GW) + (16 + 8) + 4
x -= 6 + desk_w
pill(x, desk_w)
mx = x + 4 + 8 + GW / 2
add(f'<g fill="none" stroke="{BAR_DIM}" stroke-width="1.5" stroke-linecap="round"><rect x="{mx - 2.8}" y="{CY - 7.5}" width="5.6" height="9.5" rx="2.8"/><path d="M{mx - 5.5},{CY - 1} a5.5,5.5 0 0 0 11,0 M{mx},{CY + 4.5} v3"/></g>')
hx = x + 4 + 16 + GW + 8 + 4
add(f'<path d="M{hx + 2},{CY - 5} l-5,5 l5,5" fill="none" stroke="{BAR_DIM}" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>')

vol_w = 16 + GW + CW + 3 * CW
audio_w = 4 + vol_w + 4
x -= 6 + audio_w
pill(x, audio_w)
add(g_speaker(x + 4 + 8 + 7, CY, FROST))
add(tx(x + 4 + 8 + GW + CW, MID, "35%", BAR_SIZE, FROST))

# Lamps: Roundhouse dot, Switchyard board, Waybill ring, Layover crescent, Daypress leaf, DND bell
LAMP = 16 + GW
lamps_w = 4 + 6 * LAMP + 4
lx = x - 6 - lamps_w
pill(lx, lamps_w)
cx = [lx + 4 + LAMP / 2 + i * LAMP for i in range(6)]
add(f'<circle cx="{cx[0]}" cy="{CY}" r="5.5" fill="{GO}"/>')
add(f'<rect x="{cx[1] - 5}" y="{CY - 9}" width="10" height="18" rx="4" fill="none" stroke="{FROST}" stroke-width="1.4"/>')
for dy in (-5, 0, 5):
    add(f'<circle cx="{cx[1]}" cy="{CY + dy}" r="1.8" fill="{FROST}"/>')
add(f'<circle cx="{cx[2]}" cy="{CY}" r="5.5" fill="none" stroke="{BAR_DIM}" stroke-width="1.6"/>')
# Layover crescent
add(f'<path d="M{cx[3] + 1.5},{CY - 6.5} A6.5,6.5 0 1 0 {cx[3] + 6.0},{CY + 3.0} A5.2,5.2 0 1 1 {cx[3] + 1.5},{CY - 6.5} Z" fill="{BAR_DIM}"/>')

LEAF_X = cx[4]
add(g_leaf(LEAF_X, CY, BAR_DIM, 1.05))
group(fade([(OPEN, CLICK_PIN + LAG)], 0.08, 0.08), shown=False)
add(g_leaf(LEAF_X, CY, GO, 1.05))
add("</g>")
group(fade([(CLICK_PIN + LAG, 19.35)], 0.08, 0.08), shown=False)
add(g_leaf(LEAF_X, CY, AMBER, 1.05))
add("</g>")

add(g_bell(cx[5], CY, BAR_DIM))

SONG_BAR = "Marlow Fen \u00b7 Paper Lanterns"
w_med = 10 + 18 + 8 + len(SONG_BAR) * CW + 12
px = lx - 6 - w_med
pill(px, w_med)
add(f'<use href="#song" x="{px + 10:.1f}" y="{CY - 9}" width="18" height="18"/>')
add(tx(px + 36, MID, SONG_BAR, BAR_SIZE, AMBER))
assert px - 6 >= LEFT_END, f"bar overflow by {LEFT_END - px + 6:.0f}px"

# Leaf tooltip shown cleanly once pinned and drawer closes
TIP = ["Taxus baccata (pinned)", "Dec 01 - Evergreens & Solstice \u00b7 warm-paper"]
tip_w = 24 + max(len(s) for s in TIP) * 7.2
tip_h = 20 + len(TIP) * 19
tip_x = min(LEAF_X - tip_w / 2, W - 10 - tip_w)
tip_y = BAR_Y - 10 - tip_h
group(fade([(TIP_ON, TIP_OFF)], 0.14, 0.14), shown=False)
add(f'<rect x="{tip_x:.1f}" y="{tip_y}" width="{tip_w:.1f}" height="{tip_h}" rx="10" fill="{BAR_PANEL}" stroke="{BAR_LINE}" filter="url(#shadow)"/>')
for i, s in enumerate(TIP):
    add(tx(tip_x + 12, tip_y + 25 + i * 19, s, 12, AMBER if i == 0 else DIM, 700 if i == 0 else 400))
add("</g>")

# ---------------------------------------------------------------- the drawer
STATES = [
    ("Today", "amanita-muscaria", "nord", False, (0, CLICK_NEXT + LAG)),
    ("Today", "taxus-baccata", "nord", False, (CLICK_NEXT + LAG, CLICK_CAL + LAG)),
    ("Calendar", "taxus-baccata", "nord", False, (CLICK_CAL + LAG, CLICK_CAT + LAG)),
    ("Catalog", "taxus-baccata", "nord", False, (CLICK_CAT + LAG, CLICK_TODAY + LAG)),
    ("Today", "taxus-baccata", "nord", False, (CLICK_TODAY + LAG, CLICK_PAPER + LAG)),
    ("Today", "taxus-baccata", "warm-paper", False, (CLICK_PAPER + LAG, CLICK_PIN + LAG)),
    ("Today", "taxus-baccata", "warm-paper", True, (CLICK_PIN + LAG, T)),
]
DRAWN = [(sp, *draw_drawer(tab, pid, th, pin)) for tab, pid, th, pin, sp in STATES]
DH = max(d[2] for d in DRAWN)
DX = min(max(10, LEAF_X - DRAWER_W / 2), W - 10 - DRAWER_W)
DY = BAR_Y - 8 - DH

spring_pts = [
    (0, "translateY(26px) scale(.06)"), (OPEN - 0.01, "translateY(26px) scale(.06)"),
    (OPEN + 0.10, "translateY(14px) scale(.5)"), (OPEN + 0.20, "translateY(4px) scale(.9)"),
    (OPEN + 0.30, "translateY(-1px) scale(1.035)"), (OPEN + 0.42, "translateY(0) scale(.988)"),
    (OPEN + 0.56, "scale(1.006)"), (OPEN + 0.72, "scale(1)"), (CLICK_OUT + 0.08, "scale(1)"),
    (CLOSED, "translateY(14px) scale(.4)"), (T, "translateY(14px) scale(.4)"),
]
show_pts = [
    (0, 0), (OPEN - 0.01, 0), (OPEN + 0.12, 0.85), (OPEN + 0.2, 1),
    (CLICK_OUT + 0.08, 1), (CLOSED, 0), (T, 0),
]

if STILL_T is not None:
    d_op = _eval_scalar(show_pts, STILL_T)
    d_tr = "scale(1)" if (OPEN + 0.3 <= STILL_T <= CLICK_OUT + 0.1) else "translateY(14px) scale(.4)"
    add(f'<g style="transform-origin:{LEAF_X:.1f}px {BAR_Y}px;transform:{d_tr}" opacity="{d_op:.3f}"><g transform="translate({DX:.1f},{DY:.1f})">')
else:
    k_sp = anim("transform", spring_pts)
    k_sh = anim("opacity", show_pts)
    add(f'<g class="a" style="animation-name:{k_sp},{k_sh};transform-origin:{LEAF_X:.1f}px {BAR_Y}px" opacity="0"><g transform="translate({DX:.1f},{DY:.1f})">')

for i, ((start, end), svg, h, _) in enumerate(DRAWN):
    span_end = end + 0.04 if i + 1 < len(DRAWN) else T
    group(fade([(start, span_end)], 0.04, 0.01), shown=(i == 0))
    add(f'<g transform="translate(0,{DH - h})">{svg}</g>')
    add("</g>")


def spot(idx, name):
    _, _, h, sp = DRAWN[idx]
    sx, sy = center(sp[name])
    return (DX + sx, DY + DH - h + sy)


def flash(idx, name, t_click):
    _, _, h, sp = DRAWN[idx]
    sx, sy, sw, sh = sp[name]
    add(f'<rect x="{sx:.1f}" y="{sy + DH - h:.1f}" width="{sw:.1f}" height="{sh}" rx="7" fill="#fff" fill-opacity=".18" {press_style(t_click)}/>')


flash(0, "today:next", CLICK_NEXT)
flash(1, "tab:calendar", CLICK_CAL)
flash(2, "tab:catalog", CLICK_CAT)
flash(3, "tab:today", CLICK_TODAY)
flash(4, "today:theme:paper", CLICK_PAPER)
flash(5, "today:pin", CLICK_PIN)
add("</g></g>")

# ---------------------------------------------------------------- cursor + ripples
home = (520, 440)
outside = (420, 480)
clicks = [
    (CLICK_LAMP, (LEAF_X, CY)),
    (CLICK_NEXT, spot(0, "today:next")),
    (CLICK_CAL, spot(1, "tab:calendar")),
    (CLICK_CAT, spot(2, "tab:catalog")),
    (CLICK_TODAY, spot(3, "tab:today")),
    (CLICK_PAPER, spot(4, "today:theme:paper")),
    (CLICK_PIN, spot(5, "today:pin")),
    (CLICK_OUT, outside),
]

for t_click, (rx, ry) in clicks:
    op_pts = [(0, 0), (t_click - 0.01, 0), (t_click, 0.9), (t_click + 0.42, 0), (T, 0)]
    sc_pts = [(0, "scale(.35)"), (t_click, "scale(.35)"), (t_click + 0.42, "scale(1.65)"), (T, "scale(1.65)")]
    if STILL_T is None:
        add(f'<circle class="a ripple" style="animation-name:{anim("opacity", op_pts)},{anim("transform", sc_pts)};transform-box:fill-box;transform-origin:center" cx="{rx:.1f}" cy="{ry:.1f}" r="16" fill="none" stroke="{FROST}" stroke-width="2.4" opacity="0"/>')


def tr(p):
    return f"translate({p[0] - 2:.1f}px, {p[1] - 3:.1f}px)"


cur_pts = [(0, tr(home))]
for t_click, pos in clicks:
    cur_pts += [(t_click - 0.25, tr(pos)), (t_click + 0.14, tr(pos))]
cur_pts.append((T, tr(home)))

if STILL_T is not None:
    add(f'<g id="cursor" transform="{_eval_str(cur_pts, STILL_T).replace("px", "")}">')
else:
    add(f'<g id="cursor" class="a" style="animation-name:{anim("transform", cur_pts)};animation-timing-function:cubic-bezier(.45,0,.25,1);transform:{tr(home)}">')
add('<path d="M0,0 L0,21 L5.8,16 L9.8,24.5 L13.4,22.5 L9.4,14 L17,14 Z" fill="#eceff4" stroke="#1d2024" stroke-width="1.35" stroke-linejoin="round"/>')
add("</g>")

add("</g></svg>")
out[STYLE_AT] = "<style>" + css + ("\n".join(kfs) if STILL_T is None else "") + "</style>"

target = STILL_OUT if STILL_OUT is not None else Path(__file__).with_name("hero.svg")
target.parent.mkdir(parents=True, exist_ok=True)
target.write_text("\n".join(out) + "\n", encoding="utf-8")
print(f"wrote {target} ({sum(len(s) + 1 for s in out) // 1024} KB, {len(kfs)} keyframes)")
