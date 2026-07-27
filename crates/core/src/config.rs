use std::path::PathBuf;

use directories::ProjectDirs;

/// Environment variable overrides.
const ENV_PORT: &str = "KIVOTOS_PORT";
const ENV_DATA_DIR: &str = "KIVOTOS_DATA_DIR";
const ENV_LOG: &str = "KIVOTOS_LOG";

/// Default TCP port for the embedded HTTP server.
pub const DEFAULT_PORT: u16 = 7300;

/// Default log filter.
pub const DEFAULT_LOG_LEVEL: &str = "info";

/// Application configuration.
///
/// Resolved from (in increasing precedence):
///   1. built-in defaults
///   2. config file in the data directory (`config.toml`, reserved for future use)
///   3. environment variables (`KIVOTOS_PORT`, `KIVOTOS_DATA_DIR`, `KIVOTOS_LOG`)
#[derive(Debug, Clone)]
pub struct Config {
    /// TCP port the HTTP server binds to.
    pub port: u16,
    /// Directory where the SQLite database and other state live.
    pub data_dir: PathBuf,
    /// `tracing` env-filter directive.
    pub log_level: String,
}

impl Config {
    /// Resolve configuration from defaults + environment variables.
    ///
    /// The data directory is created if it does not yet exist.
    pub fn from_env() -> std::io::Result<Self> {
        let data_dir = resolve_data_dir();
        if !data_dir.exists() {
            std::fs::create_dir_all(&data_dir)?;
        }

        let port = std::env::var(ENV_PORT)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(DEFAULT_PORT);

        let log_level = std::env::var(ENV_LOG).unwrap_or_else(|_| DEFAULT_LOG_LEVEL.to_string());

        Ok(Self {
            port,
            data_dir,
            log_level,
        })
    }

    /// Path to the SQLite database file inside the data directory.
    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("kivotos.db")
    }
}

fn resolve_data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os(ENV_DATA_DIR) {
        return PathBuf::from(dir);
    }
    if let Some(proj) = ProjectDirs::from("dev", "kivotos", "kivotos") {
        return proj.data_dir().to_path_buf();
    }
    PathBuf::from(".kivotos")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_apply_when_no_env() {
        // We cannot fully clear the env in a unit test, but we can at least
        // assert the resolver yields a usable config.
        let cfg = Config::from_env().expect("resolve config");
        assert!(cfg.port > 0);
        assert!(cfg.data_dir.is_absolute() || cfg.data_dir == PathBuf::from(".kivotos"));
    }

    #[test]
    fn env_overrides_port() {
        // SAFETY: tests run single-threaded by default within this test function;
        // we restore the previous state at the end.
        unsafe {
            std::env::set_var(ENV_PORT, "9999");
        }
        let cfg = Config::from_env().expect("resolve config");
        assert_eq!(cfg.port, 9999);
        unsafe {
            std::env::remove_var(ENV_PORT);
        }
    }
}
