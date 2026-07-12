//! Command-line surface (clap). Input and output formats are independent axes.

use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

/// Ledvar — remember what changed.
#[derive(Parser)]
#[command(name = "ledvar", version, about, long_about = None)]
pub struct Cli {
    /// Input format. `auto` detects by file extension and defaults to JSON.
    #[arg(short = 'i', long = "in", value_enum, default_value_t = InFormat::Auto, global = true)]
    pub input: InFormat,

    /// Output format. Default: the human view for `diff`, JSON otherwise.
    #[arg(short = 'o', long = "out", value_enum, global = true)]
    pub output: Option<OutFormat>,

    #[command(subcommand)]
    pub command: Command,
}

/// The available subcommands.
#[derive(Subcommand)]
pub enum Command {
    /// Check that a snapshot is well-formed.
    Validate {
        /// Snapshot file (omit or use `-` for stdin).
        file: Option<PathBuf>,
    },
    /// Print each node's identity_key and content_hash.
    Hash {
        /// Snapshot or single node (omit or use `-` for stdin).
        file: Option<PathBuf>,
    },
    /// Compare two snapshots (`<previous> <current>`), or one as a cold start
    /// (`<current> --baseline`). Human-readable unless `--out` is given.
    Diff {
        /// `<previous> <current>`, or just `<current>` with `--baseline`. `-` means stdin.
        #[arg(required = true, num_args = 1..=2, value_name = "SNAPSHOT")]
        files: Vec<PathBuf>,
        /// Cold start: compare `<current>` against no previous — every node is `Baseline`.
        #[arg(long)]
        baseline: bool,
    },
    /// Show the exact canonical bytes that get hashed, per node.
    Canon {
        /// Snapshot or single node (omit or use `-` for stdin).
        file: Option<PathBuf>,
    },
    /// Print a reference schema (which one is chosen by `--out`).
    Schema,
}

/// Input serialization formats. JSON is always available; YAML requires the `yaml`
/// build feature; XML/proto are planned.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "lower")]
pub enum InFormat {
    /// Detect by file extension; default JSON.
    Auto,
    /// JSON.
    Json,
    /// YAML (requires the `yaml` build feature).
    Yaml,
    /// XML (planned).
    Xml,
    /// Protocol Buffers text (planned).
    Proto,
}

/// Output serialization formats (machine). The `diff` human view is the default
/// when `--out` is omitted.
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "lower")]
pub enum OutFormat {
    /// JSON.
    Json,
    /// YAML (requires the `yaml` build feature).
    Yaml,
    /// XML (planned).
    Xml,
    /// Protocol Buffers text (planned).
    Proto,
}
