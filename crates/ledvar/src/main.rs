//! `ledvar` — the reference command-line tool for the Ledvar protocol.
//!
//! Thin glue: read a snapshot (any supported format) → call `ledvar-core` /
//! `ledvar-diff` → write the result. No protocol logic lives here.

#![forbid(unsafe_code)]

use clap::Parser;
use std::process::ExitCode;

mod cli;
mod commands;
mod human;
mod io;

fn main() -> ExitCode {
    match commands::run(cli::Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // A downstream reader closing the pipe (e.g. `ledvar canon f | head`) surfaces as a
            // BrokenPipe write error — that is a clean stop, not a failure, so exit 0 silently.
            if let Some(io_err) = e.downcast_ref::<std::io::Error>()
                && io_err.kind() == std::io::ErrorKind::BrokenPipe
            {
                return ExitCode::SUCCESS;
            }
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}
