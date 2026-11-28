//! XDG directories with environment overrides for isolated testing.

use std::env;
use std::path::PathBuf;

use crate::config::Config;

fn env_path(key: &str) -> Option<PathBuf> {
    env::var_os(key).filter(|v| !v.is_empty()).map(PathBuf::from)
}

pub fn home_dir() -> PathBuf {
    env_path("HOME").unwrap_or_else(|| PathBuf::from("."))
}

/// Expand leading `~/` to `$HOME/`.
pub fn expand_tilde(raw: &str) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/") {
        home_dir().join(rest)
    } else if raw == "~" {
        home_dir()
    } else {
        PathBuf::from(raw)
    }
}

pub fn config_home() -> PathBuf {
    env_path("XDG_CONFIG_HOME").unwrap_or_else(|| home_dir().join(".config"))
}

pub fn state_home() -> PathBuf {
    env_path("XDG_STATE_HOME").unwrap_or_else(|| home_dir().join(".local/state"))
}

pub fn data_home() -> PathBuf {
    env_path("XDG_DATA_HOME").unwrap_or_else(|| home_dir().join(".local/share"))
}

pub fn cache_home() -> PathBuf {
    env_path("XDG_CACHE_HOME").unwrap_or_else(|| home_dir().join(".cache"))
}

pub fn runtime_home() -> PathBuf {
    env_path("XDG_RUNTIME_DIR").unwrap_or_else(env::temp_dir)
}

pub fn config_dir() -> PathBuf {
    env_path("DAYPRESS_CONFIG_DIR").unwrap_or_else(|| config_home().join("daypress"))
}

pub fn state_dir() -> PathBuf {
    env_path("DAYPRESS_STATE_DIR").unwrap_or_else(|| state_home().join("daypress"))
}

pub fn runtime_dir() -> PathBuf {
    env_path("DAYPRESS_RUNTIME_DIR").unwrap_or_else(|| runtime_home().join("daypress"))
}

pub fn cache_dir() -> PathBuf {
    cache_home().join("daypress")
}

pub fn config_file() -> PathBuf {
    config_dir().join("config.toml")
}

pub fn style_file() -> PathBuf {
    config_dir().join("style.css")
}

pub fn state_file() -> PathBuf {
    state_dir().join("state.json")
}

pub fn last_render_png() -> PathBuf {
    cache_dir().join("current.png")
}

pub fn board_socket() -> PathBuf {
    runtime_dir().join("board.sock")
}

pub fn waybar_dir() -> PathBuf {
    config_home().join("waybar")
}

/// Resolve the active plates directory (`DAYPRESS_PLATES_DIR` -> `config.plates_dir`
/// -> `~/.local/share/daypress/plates` -> `./plates`).
pub fn resolve_plates_dir(cfg: &Config) -> PathBuf {
    if let Some(p) = env_path("DAYPRESS_PLATES_DIR") {
        return p;
    }
    if let Some(raw) = &cfg.plates_dir {
        return expand_tilde(raw);
    }
    let installed = data_home().join("daypress/plates");
    if installed.join("almanac.toml").is_file() {
        return installed;
    }
    let local = PathBuf::from("plates");
    if local.join("almanac.toml").is_file() {
        return local;
    }
    installed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_tilde_paths() {
        let home = home_dir();
        assert_eq!(expand_tilde("~/Sites/daypress"), home.join("Sites/daypress"));
        assert_eq!(expand_tilde("~"), home);
        assert_eq!(expand_tilde("/tmp/daypress"), PathBuf::from("/tmp/daypress"));
    }
}
