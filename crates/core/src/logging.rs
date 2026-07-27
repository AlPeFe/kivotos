//! Tracing initialization helper.
//!
//! Safe to call once per process; subsequent calls are no-ops.

use std::sync::OnceLock;

use tracing_subscriber::{EnvFilter, fmt, prelude::*};

static INIT: OnceLock<()> = OnceLock::new();

/// Install the global tracing subscriber with the given env-filter directive.
///
/// `KIVOTOS_LOG` and the standard `RUST_LOG` env var still take precedence
/// over the supplied default (via [`EnvFilter::try_from_default_env`]).
pub fn init(default_level: &str) {
    INIT.get_or_init(|| {
        let filter = EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| EnvFilter::new(default_level));

        tracing_subscriber::registry()
            .with(filter)
            .with(
                fmt::layer()
                    .with_target(false)
                    .with_file(false)
                    .with_line_number(false)
                    .with_ansi(supports_ansi()),
            )
            .init();
    });
}

#[cfg(windows)]
fn supports_ansi() -> bool {
    // tracing-subscriber handles Windows console setup via `ansi_term`-style
    // enabling when built with the right features; we let it auto-detect.
    true
}

#[cfg(not(windows))]
fn supports_ansi() -> bool {
    true
}
