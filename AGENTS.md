# Daypress

Daily vector botanical wallpapers for Wayland (`awww`) with OKLCH palette grading, a native gradient-filtered CIELAB + sRGB/linear-RGB de-matting tracer, a 12-month themed almanac, Switchyard scheduling, and an optional Waybar lamp + GTK4 layer-shell drawer (`daypress-board`).

## Crates

- `daypress-core`: config, XDG paths, 12-month almanac & category weights, selection state, OKLCH grader, SVG species card compositor + `resvg` rasterizer, native de-matting tracer, Waybar lamp + bar stylesheet parser. No Wayland/GTK4.
- `daypress`: single CLI & Waybar module (`bar`, `toggle`, `show`, `apply`, `next`, `pin`, `ban`, `unban`, `pick`, `bias`, `theme`, `card`, `render`, `trace`, `status`, `list`, `calendar`, `stock-check`, `doctor`).
- `daypress-board`: Linux GTK4 + `gtk4-layer-shell` drawer anchored via `bar-anchor`, with headless Broadway screenshot support (`GDK_BACKEND=broadway daypress-board --shot out.png [today|calendar|catalog]`).

## Build and test

Check `free -g` has at least 16 GB available, then run under `lowprio`:

- `lowprio cargo fmt --all -- --check`
- `lowprio cargo test --workspace --locked`
- `lowprio cargo clippy --workspace --all-targets --locked -- -D warnings`
- `lowprio cargo build --workspace --release --locked`

## Isolation

Set `DAYPRESS_CONFIG_DIR`, `DAYPRESS_STATE_DIR`, `DAYPRESS_PLATES_DIR`, and `DAYPRESS_RUNTIME_DIR` to test against isolated directories without touching the live desktop setup.

## Local install

```sh
lowprio cargo build --workspace --release --locked
install -Dm755 target/release/daypress target/release/daypress-board -t ~/.local/bin/
mkdir -p ~/.local/share/daypress/plates
cp -a plates/. ~/.local/share/daypress/plates/
```

## Notes

- Commits are conventional, atomic, with no `Co-Authored-By` trailer and never reference AI assistance.
- Never use em dashes or en dashes anywhere in prose, docs, or comments.
- Update `docs/assets/hero.py` + run `python3 docs/assets/hero.py` whenever the drawer UI changes so `docs/assets/hero.svg` and `dot-files` README checks stay in sync.
