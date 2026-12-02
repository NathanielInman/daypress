//! Runs `daypress` commands for the drawer one at a time, in order.

use crate::drawer::Msg;
use async_channel::Sender;
use std::cell::Cell;
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub struct Runner {
    queue: std::sync::mpsc::Sender<Vec<String>>,
    /// Commands sent and not yet finished.
    pending: Cell<usize>,
}

fn daypress_exe() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("daypress")))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("daypress"))
}

/// Run one command; `Err` carries what to tell the user.
fn run(args: &[String]) -> Result<(), String> {
    let out = Command::new(daypress_exe())
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("failed running daypress: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(err.lines().last().unwrap_or("command failed").trim().to_string())
}

impl Runner {
    pub fn new(tx: Sender<Msg>) -> Self {
        let (queue, jobs) = std::sync::mpsc::channel::<Vec<String>>();
        std::thread::spawn(move || {
            for args in jobs {
                if tx.send_blocking(Msg::CommandDone(run(&args).err())).is_err() {
                    return;
                }
            }
        });
        Self { queue, pending: Cell::new(0) }
    }

    pub fn send(&self, args: Vec<String>) {
        if self.queue.send(args).is_ok() {
            self.pending.set(self.pending.get() + 1);
        }
    }

    pub fn busy(&self) -> bool {
        self.pending.get() > 0
    }

    /// Note that a command reported back.
    pub fn done(&self) {
        self.pending.set(self.pending.get().saturating_sub(1));
    }
}
