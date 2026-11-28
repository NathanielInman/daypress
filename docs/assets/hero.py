"""Build `docs/assets/hero.svg`: animated Waybar + daypress-board + botanical wallpaper preview.

Everything above `# ---- end of the panel ----` is self-contained so
`NathanielInman/dotfiles/docs/bar/apps.py` can import and render `daypress`
directly via `draw_drawer(tab)`.
"""

from pathlib import Path
import math

FONT = "'PragmataPro Mono Liga', 'PragmataPro Mono', 'JetBrainsMono Nerd Font', 'JetBrains Mono', monospace"
SERIF = "Georgia, 'Liberation Serif', 'DejaVu Serif', serif"
BG0, BG1 = "#1d222b", "#151921"
PANEL, PANEL_LINE = "#242830", "#3b4252"
WELL, TILE, TILE_LINE = "#161a21", "#2b303a", "#3a4252"
FG, DIM = "#eceff4", "#9aa5b9"
FROST, GO, AMBER, CORAL, PURPLE, TEAL, RED = (
    "#88c0d0", "#a3be8c", "#ebcb8b", "#d08770", "#b48ead", "#8fbcbb", "#bf616a"
)
BAR_DIM = "#616e88"

ALT = (
    "Daypress botanical vector wallpaper engine in Waybar: clicking the leaf "
    "lamp opens the Daypress drawer across Today, Calendar (12 themed months), "
    "and Catalog (representation bias and specimen grid), swaps daily plates, "
    "and renders the OKLCH Nord wallpaper with Species Info Card."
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


def esc(s):
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def tx(x, y, s, size=12, fill=FG, weight=400, anchor="start", attrs=""):
    attrs = f" {attrs}" if attrs else ""
    return (
        f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" fill="{fill}" '
        f'font-weight="{weight}" text-anchor="{anchor}"{attrs}>{esc(s)}</text>'
    )


def g_leaf(cx, cy, c, s=1.0):
    """Compact botanical leaf silhouette for the lamp and header badge."""
    return (
        f'<path d="M{cx - 5.2 * s:.1f},{cy + 4.8 * s:.1f} '
        f'C{cx - 6.0 * s:.1f},{cy - 2.4 * s:.1f} {cx - 0.8 * s:.1f},{cy - 6.2 * s:.1f} {cx + 6.0 * s:.1f},{cy - 6.0 * s:.1f} '
        f'C{cx + 5.6 * s:.1f},{cy + 1.0 * s:.1f} {cx + 1.4 * s:.1f},{cy + 5.6 * s:.1f} {cx - 5.2 * s:.1f},{cy + 4.8 * s:.1f} Z" fill="{c}"/>'
        f'<path d="M{cx - 6.5 * s:.1f},{cy + 6.2 * s:.1f} L{cx + 1.5 * s:.1f},{cy - 1.6 * s:.1f}" '
        f'stroke="{WELL}" stroke-width="{1.2 * s:.2f}" stroke-linecap="round"/>'
    )


def g_cat(cat, cx, cy, size=12.0):
    """Minimal vector glyph matching daypress-board/src/icons.rs."""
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


PICS = [0]


def _specimen_svg(kind, x, y, w, h, with_card=False):
    """Stylized crisp botanical specimen scene for previews and hero backdrop."""
    PICS[0] += 1
    cid = f"sp{PICS[0]}"
    sx, sy = w / 160.0, h / 90.0
    o = [
        f'<clipPath id="{cid}"><rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" rx="8"/></clipPath>',
        f'<g clip-path="url(#{cid})"><rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" fill="#1d222b"/>',
        f'<rect x="{x + 3:.1f}" y="{y + 3:.1f}" width="{w - 6:.1f}" height="{h - 6:.1f}" fill="none" stroke="#88c0d0" stroke-opacity=".2" stroke-width=".7"/>',
    ]
    gx, gy = x + w * 0.68, y + h * 0.56
    if kind == "amanita":
        # Stylized Nord Fly Agaric + fern accent
        o.append(f'<g transform="translate({gx:.1f},{gy:.1f}) scale({min(sx, sy):.3f})">')
        o.append('<ellipse cx="-4" cy="24" rx="28" ry="6" fill="#4f4339"/>')
        o.append('<path d="M-24,22 Q-26,6 -16,-8 Q-12,6 -18,22 Z" fill="#527556"/>')
        o.append('<rect x="-5" y="-12" width="10" height="35" rx="3" fill="#d9cfb8"/>')
        o.append('<path d="M-9,-3 L9,-3 L7,3 L-7,3 Z" fill="#e5dec9"/>')
        o.append('<path d="M-26,-12 C-24,-34 24,-34 26,-12 Z" fill="#99564e"/>')
        o.append('<ellipse cx="0" cy="-12" rx="24" ry="4" fill="#dfd5bc"/>')
        for dx, dy in [(-14, -20), (-4, -25), (8, -22), (16, -16), (-7, -17)]:
            o.append(f'<circle cx="{dx}" cy="{dy}" r="2.2" fill="#e8e1cd"/>')
        o.append('</g>')
        title, sub = "Amanita muscaria", "Fly Agaric"
    elif kind == "taxus":
        o.append(f'<g transform="translate({gx:.1f},{gy:.1f}) scale({min(sx, sy):.3f})">')
        o.append('<path d="M22,26 Q2,6 -24,-18" fill="none" stroke="#7d5c45" stroke-width="3.4" stroke-linecap="round"/>')
        for nx, ny, ang in [(-16, -12, -30), (-10, -6, 40), (-2, 0, -25), (4, 6, 45), (12, 14, -25), (16, 18, 42)]:
            o.append(f'<ellipse cx="{nx}" cy="{ny}" rx="12" ry="2.6" transform="rotate({ang} {nx} {ny})" fill="#557265"/>')
        for ax, ay in [(-8, 6), (8, -6), (-18, -2)]:
            o.append(f'<circle cx="{ax}" cy="{ay}" r="5.5" fill="#c27468"/><circle cx="{ax}" cy="{ay}" r="2.2" fill="#5b3d30"/>')
        o.append('</g>')
        title, sub = "Taxus baccata", "English Yew"
    elif kind == "fern":
        o.append(f'<g transform="translate({gx:.1f},{gy:.1f}) scale({min(sx, sy):.3f})">')
        o.append('<path d="M-4,24 Q-12,0 -22,-24" fill="none" stroke="#a68a58" stroke-width="2.2" stroke-linecap="round"/>')
        o.append('<path d="M4,24 Q14,0 22,-24" fill="none" stroke="#a68a58" stroke-width="2.2" stroke-linecap="round"/>')
        for k in range(6):
            yy = 14 - k * 6
            o.append(f'<ellipse cx="{-14 + k * 0.5}" cy="{yy}" rx="9" ry="2.2" transform="rotate(-18 {-14 + k * 0.5} {yy})" fill="#7d966c"/>')
            o.append(f'<ellipse cx="{14 - k * 0.5}" cy="{yy}" rx="9" ry="2.2" transform="rotate(18 {14 - k * 0.5} {yy})" fill="#5f7a58"/>')
        o.append('</g>')
        title, sub = "Polystichum acrostichoides", "Christmas Fern"
    else:
        o.append(f'<g transform="translate({gx:.1f},{gy:.1f}) scale({min(sx, sy):.3f})">')
        o.append('<path d="M20,20 Q0,4 -20,-18" fill="none" stroke="#80654f" stroke-width="3" stroke-linecap="round"/>')
        for px, py, ang in [(-14, -14, -40), (-4, -6, 30), (6, 2, -25), (14, 10, 35)]:
            o.append(f'<ellipse cx="{px}" cy="{py}" rx="8" ry="6" transform="rotate({ang} {px} {py})" fill="#6c876e"/>')
        for bx, by in [(-8, 2), (2, -10), (10, 0)]:
            o.append(f'<circle cx="{bx}" cy="{by}" r="4.5" fill="#b45a55"/>')
        o.append('</g>')
        title, sub = "Pinus strobus", "White Pine"

    if with_card and w > 240:
        cw, ch = w * 0.35, h * 0.52
        cx, cy = x + w * 0.04, y + h * 0.14
        o.append(f'<rect x="{cx:.1f}" y="{cy:.1f}" width="{cw:.1f}" height="{ch:.1f}" rx="5" fill="#2b313e" fill-opacity=".86" stroke="#88c0d0" stroke-opacity=".3"/>')
        fs_t = max(7.0, h * 0.068)
        fs_s = max(5.5, h * 0.046)
        o.append(tx(cx + 8, cy + ch * 0.16, "DAYPRESS", fs_s * 0.85, FROST, 700, attrs='letter-spacing="1"'))
        o.append(f'<text x="{cx + 8:.1f}" y="{cy + ch * 0.36:.1f}" font-family="{SERIF}" font-style="italic" font-size="{fs_t:.1f}" font-weight="700" fill="{FG}">{esc(title)}</text>')
        o.append(tx(cx + 8, cy + ch * 0.52, sub, fs_s, GO, 600))
        o.append(f'<line x1="{cx + 8:.1f}" y1="{cy + ch * 0.62:.1f}" x2="{cx + cw - 8:.1f}" y2="{cy + ch * 0.62:.1f}" stroke="{DIM}" stroke-opacity=".3"/>')
        o.append(tx(cx + 8, cy + ch * 0.86, "nord | Dec 02", fs_s * 0.85, DIM))
    o.append("</g>")
    return "".join(o)


def _card(o, y, h):
    o.append(f'<rect x="{PAD}" y="{y}" width="{IW}" height="{h}" rx="10" fill="{WELL}" stroke="{TILE_LINE}"/>')


def _button(o, spots, name, x, y, w, text, active=False, danger=False):
    fill = "rgba(136,192,208,0.22)" if active else TILE
    stroke = FROST if active else TILE_LINE
    fg = RED if danger else FG
    o.append(f'<rect x="{x:.1f}" y="{y}" width="{w:.1f}" height="24" rx="7" fill="{fill}" stroke="{stroke}"/>')
    o.append(tx(x + w / 2, y + 16, text, 11, fg, 600, "middle"))
    if name:
        spots[name] = (x, y, w, 24)


def _today(o, spots, y):
    # Hero 16:9 specimen frame
    pw, ph = IW, 200
    o.append(_specimen_svg("amanita", PAD, y, pw, ph, with_card=True))
    y += ph + 10

    # Metadata card
    _card(o, y, 108)
    mx = PAD + 12
    o.append(f'<text x="{mx}" y="{y + 24}" font-family="{SERIF}" font-style="italic" font-size="16" font-weight="700" fill="{FG}">Amanita muscaria</text>')
    o.append(tx(mx, y + 40, "Fly Agaric - Amanitaceae", 11.5, GO, 600))
    # Category badge
    bx = PAD + IW - 76
    o.append(f'<rect x="{bx}" y="{y + 10}" width="64" height="20" rx="10" fill="{TILE}" stroke="{TILE_LINE}"/>')
    o.append(g_cat("fungi", bx + 11, y + 20, 11))
    o.append(tx(bx + 21, y + 23.5, "Fungi", 10.5, FG))
    o.append(tx(mx, y + 58, "IDENTIFICATION", 9.5, FROST, 700, attrs='letter-spacing="0.8"'))
    o.append(tx(mx, y + 73, "Scarlet cap with white veil warts; basal volva", 11, DIM))
    o.append(tx(mx, y + 90, "FIELD NOTE", 9.5, FROST, 700, attrs='letter-spacing="0.8"'))
    o.append(tx(mx, y + 104, "Mycorrhizal with birch and pine roots into frost.", 11, DIM))
    y += 118

    # Actions
    bw = (IW - 18) / 4
    _button(o, spots, "today:next", PAD, y, bw, "Next")
    _button(o, spots, "today:pin", PAD + bw + 6, y, bw, "Pin")
    _button(o, spots, "today:card", PAD + 2 * (bw + 6), y, bw, "Card On", active=True)
    _button(o, spots, "today:flag", PAD + 3 * (bw + 6), y, bw, "Flag", danger=True)
    y += 34

    # Theme preset pills
    o.append(tx(PAD, y + 8, "THEME PRESET", 9.5, DIM, 700, attrs='letter-spacing="0.8"'))
    y += 16
    themes = ["Nord", "Nord 0", "Gruvbox", "Mocha", "Paper", "Raw"]
    tw = (IW - 20) / 6
    for i, name in enumerate(themes):
        tx0 = PAD + i * (tw + 4)
        on = i == 0
        o.append(f'<rect x="{tx0:.1f}" y="{y}" width="{tw:.1f}" height="22" rx="11" fill="{"rgba(136,192,208,0.22)" if on else TILE}" stroke="{FROST if on else TILE_LINE}"/>')
        o.append(tx(tx0 + tw / 2, y + 14.5, name, 10, FG if on else DIM, 600, "middle"))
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
    mh = 42
    for idx, (mname, cnt, cats) in enumerate(MONTHS):
        col, row = idx % 4, idx // 4
        mx = PAD + col * (mw + 6)
        my = y + row * (mh + 6)
        active = idx == 11
        o.append(f'<rect x="{mx:.1f}" y="{my:.1f}" width="{mw:.1f}" height="{mh}" rx="8" fill="{"rgba(136,192,208,0.16)" if active else WELL}" stroke="{FROST if active else TILE_LINE}"/>')
        o.append(tx(mx + 8, my + 15, mname, 11, FG, 700))
        o.append(tx(mx + mw - 8, my + 15, str(cnt), 10, DIM, 400, "end"))
        for ci, c in enumerate(cats):
            o.append(g_cat(c, mx + 14 + ci * 16, my + 31, 11.5))
    y += 3 * (mh + 6) + 6

    o.append(tx(PAD, y + 10, "DECEMBER 2026 - Evergreens & Solstice", 10, DIM, 700, attrs='letter-spacing="0.7"'))
    y += 18
    dw = (IW - 24) / 7
    for i, hd in enumerate(["S", "M", "T", "W", "T", "F", "S"]):
        o.append(tx(PAD + i * (dw + 4) + dw / 2, y + 10, hd, 10, DIM, 700, "middle"))
    y += 16

    day_cats = [
        "conifer", "fungi", "fern", "conifer", "berry", "leaf", "cactus",
        "fungi", "fern", "conifer", "berry", "conifer", "fern", "conifer",
        "fungi", "cactus", "conifer", "fern", "berry", "conifer", "conifer",
        "fungi", "fern", "berry", "conifer", "cactus", "leaf", "fern",
        "fungi", "conifer", "leaf",
    ]
    for day in range(1, 32):
        cell = 2 + (day - 1)  # Dec 1 2026 starts Tuesday (col 2)
        c, r = cell % 7, cell // 7
        dx = PAD + c * (dw + 4)
        dy = y + r * 30
        sel = day == 6
        today = day == 2
        stroke = FROST if sel else (GO if today else TILE_LINE)
        fill = "rgba(136,192,208,0.18)" if sel else WELL
        o.append(f'<rect x="{dx:.1f}" y="{dy:.1f}" width="{dw:.1f}" height="26" rx="6" fill="{fill}" stroke="{stroke}"/>')
        o.append(tx(dx + dw / 2, dy + 13, str(day), 10.5, FG, 600, "middle"))
        o.append(f'<circle cx="{dx + dw / 2:.1f}" cy="{dy + 20.5:.1f}" r="2.2" fill="{CAT_COLORS[day_cats[day - 1]]}"/>')
    y += 5 * 30 + 8

    _card(o, y, 80)
    o.append(_specimen_svg("taxus", PAD + 8, y + 7, 118, 66, with_card=False))
    o.append(tx(PAD + 136, y + 20, "Dec 06 - Plate #006", 10, FROST, 700))
    o.append(tx(PAD + 136, y + 36, "Ginkgo biloba", 12, GO, 600))
    o.append(tx(PAD + 136, y + 51, "Maidenhair Tree", 11, DIM))
    _button(o, spots, "calendar:apply", PAD + 136, y + 58, 86, "Apply Today")
    _button(o, spots, "calendar:pin", PAD + 228, y + 58, 52, "Pin")
    return y + 84


def _catalog(o, spots, y):
    o.append(tx(PAD, y + 9, "REPRESENTATION BIAS", 10, DIM, 700, attrs='letter-spacing="0.8"'))
    y += 16
    bw = (IW - 6) / 2
    cats = [("conifer", "Conifer"), ("fern", "Fern"), ("fungi", "Fungi"), ("cactus", "Cactus"), ("berry", "Berry"), ("leaf", "Leaf")]
    for idx, (slug, lbl) in enumerate(cats):
        bx = PAD + (idx % 2) * (bw + 6)
        by = y + (idx // 2) * 32
        o.append(f'<rect x="{bx:.1f}" y="{by}" width="{bw:.1f}" height="27" rx="7" fill="{WELL}" stroke="{TILE_LINE}"/>')
        o.append(g_cat(slug, bx + 12, by + 13.5, 11))
        o.append(tx(bx + 23, by + 17.5, lbl, 10.5, FG))
        for wi, wlbl in enumerate(["0x", "1x", "2x"]):
            sx = bx + bw - 82 + wi * 26
            on = wi == 1
            o.append(f'<rect x="{sx:.1f}" y="{by + 4.5}" width="23" height="18" rx="5" fill="{"rgba(136,192,208,0.22)" if on else TILE}" stroke="{FROST if on else "none"}"/>')
            o.append(tx(sx + 11.5, by + 16.5, wlbl, 9.5, FG if on else DIM, 700, "middle"))
    y += 102

    # Filter pills
    fx = PAD
    for i, pill in enumerate(["All", "Conifer", "Fern", "Fungi", "Cactus"]):
        pw = len(pill) * 6.5 + 18
        on = i == 0
        o.append(f'<rect x="{fx:.1f}" y="{y}" width="{pw:.1f}" height="20" rx="10" fill="{"rgba(136,192,208,0.2)" if on else TILE}" stroke="{FROST if on else TILE_LINE}"/>')
        o.append(tx(fx + pw / 2, y + 13.5, pill, 10.5, FG if on else DIM, 600, "middle"))
        fx += pw + 5
    y += 28

    o.append(tx(PAD, y + 9, "PLATES (33 SHOWN)", 10, DIM, 700, attrs='letter-spacing="0.8"'))
    y += 16
    cw = (IW - 8) / 2
    items = [
        ("taxus", "Taxus baccata", "#001 English Yew", "conifer", False),
        ("amanita", "Amanita muscaria", "#002 Fly Agaric", "fungi", True),
        ("fern", "Polystichum acrostich...", "#003 Christmas Fern", "fern", False),
        ("pinus", "Pinus strobus", "#004 White Pine", "conifer", False),
    ]
    for idx, (sp, lat, com, cat, cur) in enumerate(items):
        cx = PAD + (idx % 2) * (cw + 8)
        cy = y + (idx // 2) * 136
        o.append(f'<rect x="{cx:.1f}" y="{cy}" width="{cw:.1f}" height="128" rx="9" fill="{WELL}" stroke="{GO if cur else TILE_LINE}"/>')
        o.append(_specimen_svg(sp, cx + 6, cy + 6, cw - 12, 82))
        o.append(tx(cx + 8, cy + 103, lat, 11, GO, 600))
        o.append(g_cat(cat, cx + 14, cy + 117, 10.5))
        o.append(tx(cx + 24, cy + 120, com, 10, DIM))
    return y + 268


def draw_drawer(tab):
    """Draw the Daypress drawer on `tab` ('Today', 'Calendar', or 'Catalog')."""
    o, spots = [], {}
    y = 56
    tw = (IW - 12) / 3
    for i, name in enumerate(TABS):
        x = PAD + i * (tw + 6)
        on = name == tab
        o.append(
            f'<rect x="{x:.1f}" y="{y}" width="{tw:.1f}" height="24" rx="8" '
            f'fill="{"rgba(136,192,208,0.18)" if on else WELL}" stroke="{FROST if on else "none"}"/>'
        )
        o.append(tx(x + tw / 2, y + 16, name, 11.5, FG if on else DIM, 600, "middle"))
        spots[f"tab:{name.lower()}"] = (x, y, tw, 24)

    body_at = len(o)
    end = {"Today": _today, "Calendar": _calendar, "Catalog": _catalog}[tab](o, spots, 90)
    if end > BODY_MAX:
        cid = f"dpclip-{tab.lower()}"
        o.insert(body_at, f'<clipPath id="{cid}"><rect x="0" y="88" width="{DRAWER_W}" height="{BODY_MAX - 88}"/></clipPath><g clip-path="url(#{cid})">')
        o.append("</g>")
        end = BODY_MAX

    foot = end + 20
    o.append(tx(PAD, foot, "1-3 tabs . n next . p pin . f flag . c card . Esc", 10, DIM))
    h = foot + 12
    head = [
        f'<rect width="{DRAWER_W}" height="{h}" rx="14" fill="{PANEL}" stroke="{PANEL_LINE}" filter="url(#shadow)"/>',
        f'<rect x="{PAD}" y="12" width="34" height="30" rx="8" fill="{WELL}"/>',
        g_leaf(PAD + 17, 27, GO, 1.15),
        tx(PAD + 44, 24, "DAYPRESS", 11, FROST, 700, attrs='letter-spacing="1.5"'),
        tx(PAD + 44, 39, "Amanita muscaria (nord)", 11.5, DIM),
        f'<rect x="{PAD + IW - 58}" y="17" width="58" height="19" rx="9.5" fill="{GO}" fill-opacity=".16"/>',
        tx(PAD + IW - 29, 30, "active", 10, GO, 700, "middle"),
    ]
    return "".join(head + o), h, spots


def center(spot):
    x, y, w, h = spot
    return (x + w / 2, y + h / 2)


# ---- end of the panel ----
# Everything above this line is imported cleanly by dot-files (`docs/bar/apps.py`).

W, H, T = 1280, 720, 18.0
CLICK_LAMP, OPEN = 0.8, 0.88
CLICK_CAL = 3.2
CLICK_CAT = 6.2
CLICK_TODAY = 9.0
CLICK_NEXT = 11.4
CLICK_PIN = 13.6
CLICK_OUT, CLOSED = 15.6, 16.05

out, kfs = [], []


def add(s):
    out.append(s)


def pct(sec):
    return f"{max(0.0, min(100.0, sec / T * 100)):.2f}%"


def frames(pts):
    name = f"k{len(kfs)}"
    rows = " ".join(f"{pct(t)} {{ {d}; }}" for t, d in pts)
    kfs.append(f"@keyframes {name} {{ {rows} }}")
    return name


def anim(prop, pts):
    return frames([(t, f"{prop}: {v}") for t, v in pts])


def fade(spans, ramp=0.16):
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
            pts += [(e, 1), (e + ramp, 0)]
    if pts[-1][0] < T:
        pts.append((T, 0))
    return anim("opacity", pts)


def style(*names, extra=""):
    return f'class="a" style="animation-name:{",".join(names)};{extra}"'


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
</defs>""")
add('<g clip-path="url(#screen)">')

# Fullscreen botanical wallpapers transitioning when clicking Next
k_wall1 = fade([(0, CLICK_NEXT), (17.2, T)], 0.35)
k_wall2 = fade([(CLICK_NEXT + 0.15, 17.1)], 0.35)
add(f'<g {style(k_wall1)}>{_specimen_svg("amanita", 0, 0, W, H, with_card=True)}</g>')
add(f'<g {style(k_wall2)} opacity="0">{_specimen_svg("taxus", 0, 0, W, H, with_card=True)}</g>')

# Floating Waybar top pill (right-hand lamps + workspace context)
add(f'<rect x="16" y="10" width="{W - 32}" height="34" rx="14" fill="#282a2e" fill-opacity=".92" stroke="{PANEL_LINE}" stroke-width=".8"/>')
add(tx(34, 31, "1  2  3  4", 12, DIM))
add(tx(138, 31, "~/Sites/daypress", 12, FG, 600))
# Lamp: green when active, amber when pinned
LAMP_X, LAMP_Y = W - 134, 27
k_lamp_go = fade([(0, CLICK_PIN), (17.2, T)], 0.12)
k_lamp_pin = fade([(CLICK_PIN + 0.08, 17.1)], 0.12)
add(f'<g {style(k_lamp_go)}>{g_leaf(LAMP_X, LAMP_Y, GO, 1.0)}</g>')
add(f'<g {style(k_lamp_pin)} opacity="0">{g_leaf(LAMP_X, LAMP_Y, AMBER, 1.0)}</g>')
add(tx(W - 96, 31, "17:14", 12, FG, 600))

# Anchored drawer under top-right Waybar lamp
DX, DY = W - DRAWER_W - 20, 52
k_draw = fade([(OPEN, CLICK_OUT)], 0.15)
k_slide = anim("transform", [
    (0, f"translate({DX}px, {DY - 10}px)"),
    (OPEN, f"translate({DX}px, {DY}px)"),
    (CLICK_OUT, f"translate({DX}px, {DY}px)"),
    (CLOSED, f"translate({DX}px, {DY - 10}px)"),
    (T, f"translate({DX}px, {DY}px)"),
])
add(f'<g {style(k_draw, k_slide, extra=f"transform:translate({DX}px, {DY}px)")}>')

svg_today, _, spots = draw_drawer("Today")
svg_cal, _, _ = draw_drawer("Calendar")
svg_cat, _, _ = draw_drawer("Catalog")

add(f'<g {style(fade([(0, CLICK_CAL), (CLICK_TODAY + 0.05, T)], 0.1))}>{svg_today}</g>')
add(f'<g {style(fade([(CLICK_CAL + 0.05, CLICK_CAT)], 0.1))} opacity="0">{svg_cal}</g>')
add(f'<g {style(fade([(CLICK_CAT + 0.05, CLICK_TODAY)], 0.1))} opacity="0">{svg_cat}</g>')
add("</g>")  # drawer

# Animated cursor + click ripples
def spot_abs(name):
    sx, sy = center(spots[name])
    return (DX + sx, DY + sy)


home = (680, 340)
outside = (DX - 120, 260)
waypoints = [
    (CLICK_LAMP, (LAMP_X, LAMP_Y)),
    (CLICK_CAL, spot_abs("tab:calendar")),
    (CLICK_CAT, spot_abs("tab:catalog")),
    (CLICK_TODAY, spot_abs("tab:today")),
    (CLICK_NEXT, spot_abs("today:next")),
    (CLICK_PIN, spot_abs("today:pin")),
    (CLICK_OUT, outside),
]

for t_click, (cx, cy) in waypoints:
    k_op = anim("opacity", [(0, 0), (t_click - 0.01, 0), (t_click, 0.9), (t_click + 0.4, 0), (T, 0)])
    k_sc = anim("transform", [(0, "scale(.4)"), (t_click, "scale(.4)"), (t_click + 0.4, "scale(1.6)"), (T, "scale(1.6)")])
    add(f'<circle class="a ripple" style="animation-name:{k_op},{k_sc};transform-box:fill-box;transform-origin:center" cx="{cx:.1f}" cy="{cy:.1f}" r="15" fill="none" stroke="{FROST}" stroke-width="2" opacity="0"/>')


def tr(p):
    return f"translate({p[0] - 2:.1f}px, {p[1] - 2:.1f}px)"


cur_pts = [(0, tr(home))]
for t_click, pos in waypoints:
    cur_pts += [(t_click - 0.28, tr(pos)), (t_click + 0.12, tr(pos))]
cur_pts.append((T, tr(home)))
k_cur = anim("transform", cur_pts)
add(f'<g id="cursor" class="a" style="animation-name:{k_cur};transform:{tr(home)}">')
add('<path d="M0,0 L0,20 L5.5,15.5 L9.5,24 L13,22 L9,13.5 L16.5,13.5 Z" fill="#eceff4" stroke="#161a21" stroke-width="1.3" stroke-linejoin="round"/>')
add("</g>")

add("</g></svg>")
out[STYLE_AT] = "<style>" + css + "\n".join(kfs) + "</style>"
target = Path(__file__).with_name("hero.svg")
target.write_text("\n".join(out) + "\n")
print(f"wrote {target} ({sum(len(s) + 1 for s in out) // 1024} KB, {len(kfs)} keyframes)")
