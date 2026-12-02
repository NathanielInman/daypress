//! Linux event loop, IPC socket, compositor drawer coordination, and config/state file watches.

use crate::drawer::{Drawer, Msg, Tab};
use async_channel::Sender;
use bar_anchor::{Anchor, drawers};
use daypress_core::config::Config;
use daypress_core::fsutil::FileLock;
use daypress_core::paths;
use daypress_core::waybar;
use gtk::gio;
use gtk::prelude::*;
use serde::Deserialize;
use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

#[derive(Deserialize)]
struct ControlMsg {
    cmd: String,
    #[serde(default)]
    anchor: Option<Anchor>,
}

struct CliOpts {
    anchor: Option<Anchor>,
    shot: Option<(String, Tab)>,
}

/// `Err` is the exit code to stop with: the arguments asked for no drawer.
fn parse_args(args: &[String]) -> Result<CliOpts, i32> {
    let usage = |msg: &str| {
        eprintln!("daypress-board: {msg}");
        Err(2)
    };
    let mut opts = CliOpts { anchor: None, shot: None };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-V" | "--version" => {
                println!("daypress-board {}", env!("CARGO_PKG_VERSION"));
                return Err(0);
            }
            "-h" | "--help" => {
                println!(
                    "daypress-board [--anchor <json>] [--shot <out.png> [today|calendar|catalog]]"
                );
                return Err(0);
            }
            "--anchor" => {
                i += 1;
                let Some(raw) = args.get(i) else { return usage("--anchor needs JSON") };
                match serde_json::from_str(raw) {
                    Ok(a) => opts.anchor = a,
                    Err(e) => return usage(&format!("--anchor: {e}")),
                }
            }
            "--shot" => {
                i += 1;
                let Some(out) = args.get(i).filter(|a| !a.starts_with('-')) else {
                    return usage("--shot needs an output file");
                };
                let tab = match args.get(i + 1).filter(|a| !a.starts_with('-')) {
                    Some(name) => {
                        i += 1;
                        match name.as_str() {
                            "today" => Tab::Today,
                            "calendar" | "cal" => Tab::Calendar,
                            "catalog" | "library" => Tab::Catalog,
                            other => return usage(&format!("unknown tab `{other}`")),
                        }
                    }
                    None => Tab::Today,
                };
                opts.shot = Some((out.clone(), tab));
            }
            other => return usage(&format!("unknown flag `{other}`")),
        }
        i += 1;
    }
    Ok(opts)
}

/// Bind the control socket. Only the holder of the board lock gets here, so a
/// socket file that is already there is stale.
fn bind_socket() -> std::io::Result<UnixListener> {
    let sock_path = paths::board_socket();
    if let Some(parent) = sock_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let _ = std::fs::remove_file(&sock_path);
    UnixListener::bind(&sock_path)
}

/// Another board is running (or just starting): have it show the drawer.
fn hand_over(anchor: Option<&Anchor>) -> i32 {
    let msg = serde_json::json!({ "cmd": "show", "anchor": anchor });
    for _ in 0..40 {
        if let Ok(mut s) = UnixStream::connect(paths::board_socket()) {
            return i32::from(writeln!(s, "{msg}").is_err());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    eprintln!("daypress-board: another board is running but does not answer");
    1
}

fn handle_client(mut stream: UnixStream, tx: &Sender<Msg>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut line = String::new();
    let Ok(n) = BufReader::new(&stream).read_line(&mut line) else {
        return;
    };
    if n == 0 {
        return;
    }
    if let Ok(msg) = serde_json::from_str::<ControlMsg>(line.trim()) {
        let m = match msg.cmd.as_str() {
            "refresh" => Msg::Refresh,
            cmd => Msg::Control { cmd: cmd.to_string(), anchor: msg.anchor },
        };
        let _ = tx.send_blocking(m);
        let _ = writeln!(stream, "{{\"ok\":true}}");
    } else {
        let _ = writeln!(stream, "{{\"ok\":false,\"error\":\"invalid control json\"}}");
    }
}

fn file_mtime(path: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

fn start_watches(tx: Sender<Msg>) {
    let watch_paths: Vec<(PathBuf, bool)> = vec![
        (paths::state_file(), false),
        (paths::resolve_plates_dir(&load_config()).join("almanac.toml"), false),
        (paths::config_file(), true),
        (paths::style_file(), true),
        (waybar::style_path(), true),
    ];
    std::thread::spawn(move || {
        let mut prev: Vec<Option<SystemTime>> =
            watch_paths.iter().map(|(p, _)| file_mtime(p)).collect();
        loop {
            std::thread::sleep(Duration::from_millis(400));
            let mut need_refresh = false;
            let mut need_restyle = false;
            for (idx, (path, restyle)) in watch_paths.iter().enumerate() {
                let now = file_mtime(path);
                if now != prev[idx] {
                    prev[idx] = now;
                    need_refresh = true;
                    if *restyle {
                        need_restyle = true;
                    }
                }
            }
            if need_restyle {
                let _ = tx.send_blocking(Msg::Restyle);
            } else if need_refresh {
                let _ = tx.send_blocking(Msg::Refresh);
            }
        }
    });
}

pub fn load_config() -> Config {
    Config::load(&paths::config_file()).unwrap_or_default()
}

pub fn find_monitor(connector: &str) -> Option<gtk::gdk::Monitor> {
    let display = gtk::gdk::Display::default()?;
    let list = display.monitors();
    for i in 0..list.n_items() {
        if let Some(obj) = list.item(i)
            && let Ok(mon) = obj.downcast::<gtk::gdk::Monitor>()
            && mon.connector().as_deref() == Some(connector)
        {
            return Some(mon);
        }
    }
    None
}

pub fn run() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opts = match parse_args(&args) {
        Ok(o) => o,
        Err(code) => return code,
    };
    let (anchor, shot) = (opts.anchor, opts.shot);
    let is_shot = shot.is_some();

    // One board per runtime dir; the lock is held until the process ends.
    let mut listener = None;
    let _lock = if is_shot {
        None
    } else {
        match FileLock::try_acquire(&paths::board_lock()) {
            Ok(None) => return hand_over(anchor.as_ref()),
            Ok(lock) => {
                match bind_socket() {
                    Ok(l) => listener = Some(l),
                    Err(e) => {
                        eprintln!("daypress-board: control socket: {e}");
                        return 1;
                    }
                }
                lock
            }
            Err(e) => {
                eprintln!("daypress-board: {e:#}");
                return 1;
            }
        }
    };
    let listener = RefCell::new(listener);

    let app = gtk::Application::new(None::<&str>, gio::ApplicationFlags::NON_UNIQUE);
    let (tx, rx) = async_channel::unbounded::<Msg>();
    let saved = Rc::new(Cell::new(false));
    let shot_saved = saved.clone();

    app.connect_activate(move |app| {
        let cfg = load_config();
        crate::theme::apply(&cfg);

        let drawer = Drawer::new(app, tx.clone(), !is_shot);
        if let Some((out, tab)) = &shot {
            drawer.shoot(out.clone(), *tab, app.clone(), shot_saved.clone());
            return;
        }

        let tx_other = tx.clone();
        let drawers_guard = (!paths::is_isolated())
            .then(|| {
                drawers::listen("daypress", move || {
                    let _ = tx_other.send_blocking(Msg::OtherDrawerOpened);
                })
                .inspect_err(|e| eprintln!("daypress-board: drawer socket: {e}"))
                .ok()
            })
            .flatten();

        if let Some(listener) = listener.borrow_mut().take() {
            let tx_sock = tx.clone();
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    handle_client(stream, &tx_sock);
                }
            });
        }
        start_watches(tx.clone());

        std::mem::forget(app.hold());
        drawer.handle(Msg::Control { cmd: "show".into(), anchor: anchor.clone() });

        let d = drawer.clone();
        let rx = rx.clone();
        gtk::glib::spawn_future_local(async move {
            let _guard = drawers_guard;
            while let Ok(msg) = rx.recv().await {
                d.handle(msg);
            }
        });
    });

    let code: i32 = app.run_with_args::<&str>(&[]).into();
    if is_shot && !saved.get() { code.max(1) } else { code }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(raw: &[&str]) -> Result<CliOpts, i32> {
        parse_args(&raw.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn reads_a_shot_and_its_tab() {
        let shot = |raw: &[&str]| parse(raw).ok().and_then(|o| o.shot);
        assert!(shot(&["--shot", "a.png"]) == Some(("a.png".into(), Tab::Today)));
        assert!(shot(&["--shot", "a.png", "catalog"]) == Some(("a.png".into(), Tab::Catalog)));
        assert!(shot(&[]).is_none() && parse(&[]).is_ok());
    }

    #[test]
    fn refuses_what_it_does_not_understand() {
        for raw in [
            &["--shot"][..],
            &["--shot", "--anchor", "x"],
            &["--shot", "a.png", "nope"],
            &["--anchor"],
            &["--anchor", "x"],
            &["extra"],
        ] {
            assert_eq!(parse(raw).err(), Some(2), "{raw:?}");
        }
    }
}
