//! `daypress`: daily botanical wallpaper runner, tracer, renderer, and Waybar module.

use anyhow::{Context, Result, anyhow, bail};
use chrono::{Datelike, Local, NaiveDate};
use daypress_core::almanac::{Almanac, Category, month_theme};
use daypress_core::config::Config;
use daypress_core::lamp::Lamp;
use daypress_core::oklch::ThemePreset;
use daypress_core::paths;
use daypress_core::render::{self, options_from_config};
use daypress_core::state::{State, mm_dd_key};
use daypress_core::trace::{TraceOptions, trace_file};
use serde_json::json;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, SystemTime};

const USAGE: &str = "\
daypress: daily botanical vector wallpapers for Wayland

Usage:
  daypress bar                    Waybar custom module (prints JSON lines on changes)
  daypress toggle [--center]      Open or close the daypress-board drawer
  daypress show [--center]        Open the daypress-board drawer
  daypress apply [opts]           Render and apply today's wallpaper via awww
     [--date YYYY-MM-DD] [--plate <id>] [--theme <name>] [--no-card] [--dry-run]
  daypress next                   Swap today to the next in-season plate and apply
  daypress pin [<id>|off]         Pin today (or <id>), or release an active pin
  daypress ban [<id>] [--reason <text>]
                                  Flag a defective plate and swap away immediately
  daypress unban <id>             Clear a flag on a plate
  daypress pick <id> [--day MM-DD]
                                  Assign a plate to today (or MM-DD) and apply
  daypress bias <cat> <0|1|2>     Set representation weight (conifer|fern|fungi|cactus|berry|leaf)
  daypress theme <name>           Set default theme (nord, nord0, gruvbox, catppuccin, warm-paper, raw)
  daypress card <on|off>          Toggle the left-side Species Info Card on desktop renders
  daypress render <id> --out <png> [--theme <name>] [--width W] [--height H] [--no-card] [--no-matte]
  daypress trace <raster> --out <svg> [--max-k 12] [--k N] [--no-demat] [--json]
  daypress status                 Print active wallpaper and pool summary
  daypress list [--cat <cat>]     List cataloged plates
  daypress calendar [--month N]   Show themed calendar slots (1..12)
  daypress stock-check [--min-days N]
                                  Exit non-zero with error line when unseen stock runs low
  daypress doctor                 Verify config, plates, potrace, and awww setup
  daypress --version
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match run(&args) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e:#}");
            1
        }
    };
    std::process::exit(code);
}

fn load_ctx() -> Result<(Config, Almanac, State)> {
    let cfg = Config::load(&paths::config_file())?;
    let pdir = paths::resolve_plates_dir(&cfg);
    let almanac = Almanac::load(&pdir)?;
    let state = State::load(&paths::state_file())?;
    Ok((cfg, almanac, state))
}

fn active_theme(cfg: &Config, state: &State, override_name: Option<&str>) -> Result<ThemePreset> {
    let name = override_name.or(state.theme_override.as_deref()).unwrap_or(&cfg.theme);
    ThemePreset::parse(name, cfg.custom_bg.as_deref())
}

fn active_show_card(cfg: &Config, state: &State, no_card_flag: bool) -> bool {
    if no_card_flag {
        return false;
    }
    state.show_card_override.unwrap_or(cfg.show_card)
}

fn run_apply_command(apply_cmd: &str, png_path: &std::path::Path) -> Result<()> {
    let quoted = format!("'{}'", png_path.to_string_lossy().replace('\'', "'\\''"));
    let cmd_str = apply_cmd.replace("{path}", &quoted);
    let status = Command::new("sh")
        .args(["-c", &cmd_str])
        .status()
        .with_context(|| format!("running `{cmd_str}`"))?;
    if !status.success() {
        bail!("apply command exited with {status}: `{cmd_str}`");
    }
    Ok(())
}

fn notify_board_refresh() {
    if let Ok(mut s) = UnixStream::connect(paths::board_socket()) {
        let _ = writeln!(s, "{{\"cmd\":\"refresh\"}}");
    }
}

struct ApplyOpts<'a> {
    date: NaiveDate,
    theme_ovr: Option<&'a str>,
    no_card: bool,
    dry_run: bool,
}

fn apply_plate_to_desktop(
    cfg: &Config,
    almanac: &Almanac,
    state: &mut State,
    plate_id: &str,
    opts: &ApplyOpts<'_>,
) -> Result<()> {
    let plate = almanac.get(plate_id).ok_or_else(|| anyhow!("unknown plate `{plate_id}`"))?;
    let raw_svg = almanac.read_svg(&plate.id)?;
    let theme = active_theme(cfg, state, opts.theme_ovr)?;
    let show_card = active_show_card(cfg, state, opts.no_card);
    let date_label = format!(
        "{} {:02} - NO. {:03}",
        opts.date.format("%b").to_string().to_uppercase(),
        opts.date.day(),
        plate.number
    );
    let r_opts =
        options_from_config(cfg, &theme, cfg.width, cfg.height, show_card, Some(&date_label));
    let out_png = paths::last_render_png();
    render::render_to_file(&raw_svg, plate, &r_opts, &out_png)?;

    if !opts.dry_run
        && let Err(e) = run_apply_command(&cfg.apply_cmd, &out_png)
    {
        let msg = format!("{e:#}");
        state.last_error = Some(msg.clone());
        let _ = state.save_atomic(&paths::state_file());
        notify_board_refresh();
        bail!("{msg}");
    }

    state.record_applied(&plate.id, opts.date);
    state.save_atomic(&paths::state_file())?;
    notify_board_refresh();
    println!("applied {} ({}) -> {}", plate.latin, plate.id, out_png.display());
    Ok(())
}

fn run(args: &[String]) -> Result<i32> {
    let Some(cmd) = args.first() else {
        print!("{USAGE}");
        return Ok(0);
    };
    let rest = &args[1..];
    match cmd.as_str() {
        "bar" => cmd_bar(),
        cmd @ ("toggle" | "show") => cmd_toggle(cmd == "toggle", rest),
        "apply" => cmd_apply(rest),
        "next" => cmd_next(),
        "pin" => cmd_pin(rest),
        "ban" => cmd_ban(rest),
        "unban" => cmd_unban(rest),
        "pick" => cmd_pick(rest),
        "bias" => cmd_bias(rest),
        "theme" => cmd_theme(rest),
        "card" => cmd_card(rest),
        "render" => cmd_render(rest),
        "trace" => cmd_trace(rest),
        "status" => cmd_status(),
        "list" => cmd_list(rest),
        "calendar" => cmd_calendar(rest),
        "stock-check" => cmd_stock_check(rest),
        "doctor" => cmd_doctor(),
        "-V" | "--version" | "version" => {
            println!("daypress {}", env!("CARGO_PKG_VERSION"));
            Ok(0)
        }
        "-h" | "--help" | "help" => {
            print!("{USAGE}");
            Ok(0)
        }
        other => bail!("unknown subcommand `{other}` (`daypress --help` lists them)"),
    }
}

fn file_mtime(path: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

fn cmd_bar() -> Result<i32> {
    let mut out = std::io::stdout().lock();
    let mut last_line = String::new();
    let mut last_state_mt: Option<SystemTime> = None;
    let mut last_cfg_mt: Option<SystemTime> = None;
    let mut last_day: Option<NaiveDate> = None;

    loop {
        let today = Local::now().date_naive();
        let state_p = paths::state_file();
        let cfg_p = paths::config_file();
        let st_mt = file_mtime(&state_p);
        let cf_mt = file_mtime(&cfg_p);

        if st_mt != last_state_mt
            || cf_mt != last_cfg_mt
            || last_day != Some(today)
            || last_line.is_empty()
        {
            last_state_mt = st_mt;
            last_cfg_mt = cf_mt;
            last_day = Some(today);

            let cfg = Config::load(&cfg_p).unwrap_or_default();
            let pdir = paths::resolve_plates_dir(&cfg);
            let alm = Almanac::load(&pdir).ok();
            let st = State::load(&state_p).unwrap_or_default();
            let line =
                Lamp::build(alm.as_ref(), &st, &cfg, today).with_pango_tooltip().to_json_line();

            if line != last_line {
                writeln!(out, "{line}")?;
                out.flush()?;
                last_line = line;
            }
        }
        std::thread::sleep(Duration::from_millis(350));
    }
}

fn cmd_toggle(is_toggle: bool, rest: &[String]) -> Result<i32> {
    let cfg = Config::load(&paths::config_file()).unwrap_or_default();
    let hint = daypress_core::waybar::load_layout().unwrap_or_default().hint();
    let center = rest.iter().any(|a| a == "--center");
    let anchor = bar_anchor::anchor(&cfg.bar.namespace, hint, center);
    let cmd_name = if is_toggle { "toggle" } else { "show" };
    let msg = json!({ "cmd": cmd_name, "anchor": anchor });

    if let Ok(mut sock) = UnixStream::connect(paths::board_socket()) {
        writeln!(sock, "{msg}")?;
        sock.set_read_timeout(Some(Duration::from_secs(2)))?;
        let mut resp = String::new();
        let _ = BufReader::new(sock).read_line(&mut resp);
        return Ok(0);
    }

    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("daypress-board")))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("daypress-board"));

    let mut command = Command::new(&exe);
    if let Some(a) = &anchor {
        command.arg("--anchor").arg(serde_json::to_string(a)?);
    }
    command.spawn().with_context(|| format!("spawning `{}`", exe.display()))?;
    Ok(0)
}

fn cmd_apply(rest: &[String]) -> Result<i32> {
    let (cfg, almanac, mut state) = load_ctx()?;
    let mut date = Local::now().date_naive();
    let mut plate_ovr: Option<String> = None;
    let mut theme_ovr: Option<String> = None;
    let mut no_card = false;
    let mut dry_run = false;

    let mut i = 0;
    while i < rest.len() {
        match rest[i].as_str() {
            "--date" => {
                i += 1;
                let s = rest.get(i).ok_or_else(|| anyhow!("missing value for --date"))?;
                date = NaiveDate::parse_from_str(s, "%Y-%m-%d")?;
            }
            "--plate" => {
                i += 1;
                plate_ovr = Some(rest.get(i).ok_or_else(|| anyhow!("missing --plate id"))?.clone());
            }
            "--theme" => {
                i += 1;
                theme_ovr =
                    Some(rest.get(i).ok_or_else(|| anyhow!("missing --theme name"))?.clone());
            }
            "--no-card" => no_card = true,
            "--dry-run" => dry_run = true,
            flag => bail!("unknown flag `{flag}` for `daypress apply`"),
        }
        i += 1;
    }

    let id = if let Some(id) = plate_ovr {
        id
    } else {
        state
            .resolve_plate(&almanac, date, cfg.cycle)
            .ok_or_else(|| anyhow!("no usable unflagged botanical plates found"))?
            .plate
            .id
            .clone()
    };

    let opts = ApplyOpts { date, theme_ovr: theme_ovr.as_deref(), no_card, dry_run };
    apply_plate_to_desktop(&cfg, &almanac, &mut state, &id, &opts)?;
    Ok(0)
}

fn cmd_next() -> Result<i32> {
    let (cfg, almanac, mut state) = load_ctx()?;
    let today = Local::now().date_naive();
    let id = state
        .next_plate(&almanac, today)
        .ok_or_else(|| anyhow!("no alternative unflagged plate to swap to"))?;
    let opts = ApplyOpts { date: today, theme_ovr: None, no_card: false, dry_run: false };
    apply_plate_to_desktop(&cfg, &almanac, &mut state, &id, &opts)?;
    Ok(0)
}

fn cmd_pin(rest: &[String]) -> Result<i32> {
    let (cfg, almanac, mut state) = load_ctx()?;
    let today = Local::now().date_naive();
    match rest.first().map(String::as_str) {
        Some("off") | Some("--off") => {
            state.pinned_plate = None;
            state.save_atomic(&paths::state_file())?;
            notify_board_refresh();
            println!("pin released");
        }
        Some(id) => {
            if almanac.get(id).is_none() {
                bail!("unknown plate `{id}`");
            }
            state.pinned_plate = Some(id.to_string());
            let opts = ApplyOpts { date: today, theme_ovr: None, no_card: false, dry_run: false };
            apply_plate_to_desktop(&cfg, &almanac, &mut state, id, &opts)?;
        }
        None => {
            let target = state
                .current_plate
                .clone()
                .or_else(|| {
                    state.resolve_plate(&almanac, today, cfg.cycle).map(|c| c.plate.id.clone())
                })
                .ok_or_else(|| anyhow!("no active plate to pin"))?;
            if state.pinned_plate.as_deref() == Some(target.as_str()) {
                state.pinned_plate = None;
                state.save_atomic(&paths::state_file())?;
                notify_board_refresh();
                println!("unpinned {target}");
            } else {
                state.pinned_plate = Some(target.clone());
                state.save_atomic(&paths::state_file())?;
                notify_board_refresh();
                println!("pinned {target}");
            }
        }
    }
    Ok(0)
}

fn cmd_ban(rest: &[String]) -> Result<i32> {
    let (cfg, almanac, mut state) = load_ctx()?;
    let today = Local::now().date_naive();
    let mut id: Option<String> = None;
    let mut reason = "Flagged by user".to_string();
    let mut i = 0;
    while i < rest.len() {
        match rest[i].as_str() {
            "--reason" => {
                i += 1;
                reason = rest.get(i).ok_or_else(|| anyhow!("missing value for --reason"))?.clone();
            }
            arg if id.is_none() && !arg.starts_with("--") => id = Some(arg.to_string()),
            other => bail!("unexpected argument `{other}` for `daypress ban`"),
        }
        i += 1;
    }

    let target = id
        .or_else(|| state.current_plate.clone())
        .ok_or_else(|| anyhow!("specify a plate id or apply one first"))?;
    if almanac.get(&target).is_none() {
        bail!("unknown plate `{target}`");
    }

    let was_current = state.current_plate.as_deref() == Some(target.as_str());
    state.flagged.insert(target.clone(), reason.clone());
    if state.pinned_plate.as_deref() == Some(target.as_str()) {
        state.pinned_plate = None;
    }

    if was_current && let Some(next_id) = state.next_plate(&almanac, today) {
        let opts = ApplyOpts { date: today, theme_ovr: None, no_card: false, dry_run: false };
        apply_plate_to_desktop(&cfg, &almanac, &mut state, &next_id, &opts)?;
        println!("flagged {target} ({reason}) and swapped to {next_id}");
        return Ok(0);
    }
    state.save_atomic(&paths::state_file())?;
    notify_board_refresh();
    println!("flagged {target} ({reason})");
    Ok(0)
}

fn cmd_unban(rest: &[String]) -> Result<i32> {
    let (_, _, mut state) = load_ctx()?;
    let id = rest.first().ok_or_else(|| anyhow!("usage: daypress unban <id>"))?;
    if state.flagged.remove(id).is_some() {
        state.save_atomic(&paths::state_file())?;
        notify_board_refresh();
        println!("cleared flag on {id}");
    } else {
        println!("{id} was not flagged");
    }
    Ok(0)
}

fn cmd_pick(rest: &[String]) -> Result<i32> {
    let (cfg, almanac, mut state) = load_ctx()?;
    let id = rest.first().ok_or_else(|| anyhow!("usage: daypress pick <id> [--day MM-DD]"))?;
    if almanac.get(id).is_none() {
        bail!("unknown plate `{id}`");
    }
    let today = Local::now().date_naive();
    let mut slot = mm_dd_key(today);
    let mut apply_now = true;
    if let Some(flag) = rest.get(1)
        && flag == "--day"
    {
        slot = rest.get(2).ok_or_else(|| anyhow!("missing MM-DD after --day"))?.clone();
        apply_now = slot == mm_dd_key(today);
    }

    state.day_overrides.insert(slot.clone(), id.clone());
    state.pinned_plate = None;
    if apply_now {
        let opts = ApplyOpts { date: today, theme_ovr: None, no_card: false, dry_run: false };
        apply_plate_to_desktop(&cfg, &almanac, &mut state, id, &opts)?;
    } else {
        state.save_atomic(&paths::state_file())?;
        notify_board_refresh();
        println!("scheduled {id} for {slot}");
    }
    Ok(0)
}

fn cmd_bias(rest: &[String]) -> Result<i32> {
    let (_, _, mut state) = load_ctx()?;
    if rest.len() != 2 {
        bail!("usage: daypress bias <conifer|fern|fungi|cactus|berry|leaf> <0|1|2>");
    }
    let cat =
        Category::from_str_ci(&rest[0]).ok_or_else(|| anyhow!("unknown category `{}`", rest[0]))?;
    let w: u8 = rest[1].parse().context("weight must be 0, 1, or 2")?;
    if w > 2 {
        bail!("weight must be 0, 1, or 2");
    }
    state.weights.insert(cat, w);
    state.save_atomic(&paths::state_file())?;
    notify_board_refresh();
    println!("weight {} = {w}x", cat.slug());
    Ok(0)
}

fn cmd_theme(rest: &[String]) -> Result<i32> {
    let (cfg, almanac, mut state) = load_ctx()?;
    let raw = rest.first().ok_or_else(|| anyhow!("usage: daypress theme <name|default>"))?;
    if raw == "default" {
        state.theme_override = None;
    } else {
        let preset = ThemePreset::parse(raw, cfg.custom_bg.as_deref())?;
        state.theme_override = Some(preset.name());
    }
    let today = Local::now().date_naive();
    if let Some(cur) = state.current_plate.clone() {
        let opts = ApplyOpts { date: today, theme_ovr: None, no_card: false, dry_run: false };
        apply_plate_to_desktop(&cfg, &almanac, &mut state, &cur, &opts)?;
    } else {
        state.save_atomic(&paths::state_file())?;
        notify_board_refresh();
    }
    Ok(0)
}

fn cmd_card(rest: &[String]) -> Result<i32> {
    let (cfg, almanac, mut state) = load_ctx()?;
    let v = match rest.first().map(String::as_str) {
        Some("on" | "true") => true,
        Some("off" | "false") => false,
        _ => bail!("usage: daypress card <on|off>"),
    };
    state.show_card_override = Some(v);
    let today = Local::now().date_naive();
    if let Some(cur) = state.current_plate.clone() {
        let opts = ApplyOpts { date: today, theme_ovr: None, no_card: false, dry_run: false };
        apply_plate_to_desktop(&cfg, &almanac, &mut state, &cur, &opts)?;
    } else {
        state.save_atomic(&paths::state_file())?;
        notify_board_refresh();
    }
    Ok(0)
}

fn cmd_render(rest: &[String]) -> Result<i32> {
    let (cfg, almanac, state) = load_ctx()?;
    let id = rest.first().ok_or_else(|| anyhow!("usage: daypress render <id> --out <png>"))?;
    let plate = almanac.get(id).ok_or_else(|| anyhow!("unknown plate `{id}`"))?;
    let raw_svg = almanac.read_svg(id)?;

    let mut out_png: Option<PathBuf> = None;
    let mut theme_name: Option<String> = None;
    let mut width = cfg.width;
    let mut height = cfg.height;
    let mut no_card = false;
    let mut no_matte = false;

    let mut i = 1;
    while i < rest.len() {
        match rest[i].as_str() {
            "--out" => {
                i += 1;
                out_png =
                    Some(PathBuf::from(rest.get(i).ok_or_else(|| anyhow!("missing --out path"))?));
            }
            "--theme" => {
                i += 1;
                theme_name =
                    Some(rest.get(i).ok_or_else(|| anyhow!("missing --theme name"))?.clone());
            }
            "--width" => {
                i += 1;
                width = rest.get(i).ok_or_else(|| anyhow!("missing --width"))?.parse()?;
            }
            "--height" => {
                i += 1;
                height = rest.get(i).ok_or_else(|| anyhow!("missing --height"))?.parse()?;
            }
            "--no-card" => no_card = true,
            "--no-matte" => no_matte = true,
            other => bail!("unknown flag `{other}` for `daypress render`"),
        }
        i += 1;
    }

    let out_png = out_png.ok_or_else(|| anyhow!("--out <png> is required"))?;
    let theme = active_theme(&cfg, &state, theme_name.as_deref())?;
    let date_label = format!("DAYPRESS - NO. {:03}", plate.number);
    let mut opts = options_from_config(&cfg, &theme, width, height, !no_card, Some(&date_label));
    opts.show_matte = !no_matte;
    render::render_to_file(&raw_svg, plate, &opts, &out_png)?;
    println!("rendered {} ({width}x{height}, {}) -> {}", plate.id, theme.name(), out_png.display());
    Ok(0)
}

fn cmd_trace(rest: &[String]) -> Result<i32> {
    let src = rest.first().ok_or_else(|| anyhow!("usage: daypress trace <raster> --out <svg>"))?;
    let mut out_svg: Option<PathBuf> = None;
    let mut opts = TraceOptions::default();
    let mut json_out = false;

    let mut i = 1;
    while i < rest.len() {
        match rest[i].as_str() {
            "--out" => {
                i += 1;
                out_svg =
                    Some(PathBuf::from(rest.get(i).ok_or_else(|| anyhow!("missing --out path"))?));
            }
            "--max-k" => {
                i += 1;
                opts.max_k = rest.get(i).ok_or_else(|| anyhow!("missing --max-k"))?.parse()?;
            }
            "--k" => {
                i += 1;
                opts.fixed_k = Some(rest.get(i).ok_or_else(|| anyhow!("missing --k"))?.parse()?);
            }
            "--no-demat" => opts.apply_demat = false,
            "--turdsize" => {
                i += 1;
                opts.turdsize =
                    Some(rest.get(i).ok_or_else(|| anyhow!("missing --turdsize"))?.parse()?);
            }
            "--json" => json_out = true,
            other => bail!("unknown flag `{other}` for `daypress trace`"),
        }
        i += 1;
    }

    let out_svg = out_svg.ok_or_else(|| anyhow!("--out <svg> is required"))?;
    let res = trace_file(std::path::Path::new(src), &opts)?;
    if let Some(parent) = out_svg.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&out_svg, &res.svg)?;

    if json_out {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "width": res.width,
                "height": res.height,
                "bg_hex": res.bg_hex,
                "k_selected": res.k_selected,
                "contours": res.contours,
                "svg_bytes": res.svg_bytes,
                "fg_mean_de": res.fg_mean_de,
                "reassigned_to_bg": res.reassigned_to_bg,
                "reassigned_to_fg": res.reassigned_to_fg,
                "colors": res.colors,
            }))?
        );
    } else {
        println!(
            "traced {} ({}x{}) -> {} (k={}, {} contours, {:.1} KB, mean dE {:.2}, bg {})",
            src,
            res.width,
            res.height,
            out_svg.display(),
            res.k_selected,
            res.contours,
            res.svg_bytes as f64 / 1024.0,
            res.fg_mean_de,
            res.bg_hex
        );
    }
    Ok(0)
}

fn cmd_status() -> Result<i32> {
    let (cfg, almanac, state) = load_ctx()?;
    let today = Local::now().date_naive();
    let lamp = Lamp::build(Some(&almanac), &state, &cfg, today);
    println!("{}", lamp.tooltip);
    println!(
        "theme: {} | card: {} | plates_dir: {} | flagged: {} | seen: {}/{}",
        active_theme(&cfg, &state, None)?.name(),
        active_show_card(&cfg, &state, false),
        almanac.dir.display(),
        state.flagged.len(),
        state.seen.len(),
        almanac.plates.len()
    );
    Ok(0)
}

fn cmd_list(rest: &[String]) -> Result<i32> {
    let (_, almanac, state) = load_ctx()?;
    let mut cat_filter: Option<Category> = None;
    let mut i = 0;
    while i < rest.len() {
        if rest[i] == "--cat" {
            i += 1;
            let raw = rest.get(i).ok_or_else(|| anyhow!("missing category after --cat"))?;
            cat_filter = Some(
                Category::from_str_ci(raw).ok_or_else(|| anyhow!("unknown category `{raw}`"))?,
            );
        } else {
            bail!("unknown argument `{}`", rest[i]);
        }
        i += 1;
    }

    for p in &almanac.plates {
        if cat_filter.is_some_and(|c| c != p.category) {
            continue;
        }
        let slot = p.day_slot.as_deref().unwrap_or("--");
        let flag = if state.is_flagged(&p.id) { " [FLAGGED]" } else { "" };
        println!(
            "{:03} {:<24} {:<8} {:<10} {} ({}){flag}",
            p.number,
            p.id,
            slot,
            p.category.slug(),
            p.latin,
            p.common
        );
    }
    Ok(0)
}

fn cmd_calendar(rest: &[String]) -> Result<i32> {
    let (_, almanac, state) = load_ctx()?;
    let today = Local::now().date_naive();
    let mut month = today.month();
    if rest.first().map(String::as_str) == Some("--month") {
        month = rest.get(1).ok_or_else(|| anyhow!("missing month 1..12"))?.parse()?;
    }
    if !(1..=12).contains(&month) {
        bail!("month must be 1..12");
    }
    let mt = month_theme(month);
    let plates = almanac.for_month(month);
    println!("{} ({}) - {} plates", mt.name, mt.focus, plates.len());
    for p in plates {
        let slot = p.day_slot.as_deref().unwrap_or("pool ");
        let flag = if state.is_flagged(&p.id) { " [FLAGGED]" } else { "" };
        println!(
            "  {}  {} {:<10} {} - {}{flag}",
            slot,
            p.category.symbol(),
            p.category.label(),
            p.latin,
            p.common
        );
    }
    Ok(0)
}

fn cmd_stock_check(rest: &[String]) -> Result<i32> {
    let (cfg, almanac, state) = load_ctx()?;
    let mut min_days = cfg.min_stock_days;
    if rest.first().map(String::as_str) == Some("--min-days") {
        min_days = rest.get(1).ok_or_else(|| anyhow!("missing --min-days count"))?.parse()?;
    }
    match state.stock_check(&almanac, min_days, cfg.cycle) {
        Ok(()) => {
            println!(
                "ok: {} unseen plates ready (minimum: {min_days})",
                state.unseen_count(&almanac)
            );
            Ok(0)
        }
        Err(reason) => bail!("{reason}"),
    }
}

fn cmd_doctor() -> Result<i32> {
    let cfg = Config::load(&paths::config_file()).unwrap_or_default();
    let pdir = paths::resolve_plates_dir(&cfg);
    let almanac_ok = Almanac::load(&pdir);
    let has_potrace = Command::new("potrace")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    let has_awww =
        Command::new("awww").arg("--version").output().map(|o| o.status.success()).unwrap_or(false);
    let has_board = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("daypress-board")))
        .is_some_and(|p| p.is_file());

    println!("config:     {}", paths::config_file().display());
    println!("state:      {}", paths::state_file().display());
    println!("plates_dir: {}", pdir.display());
    match &almanac_ok {
        Ok(a) => println!("almanac:    ok ({} plates)", a.plates.len()),
        Err(e) => println!("almanac:    FAIL ({e:#})"),
    }
    println!("potrace:    {}", if has_potrace { "ok" } else { "MISSING" });
    println!("awww:       {}", if has_awww { "ok" } else { "MISSING" });
    println!("board bin:  {}", if has_board { "ok" } else { "MISSING" });

    if almanac_ok.is_err() || !has_potrace || !has_awww {
        return Ok(1);
    }
    Ok(0)
}
