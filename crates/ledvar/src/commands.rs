//! The five subcommands. Each is thin: read → core/diff → write.

use crate::cli::{Cli, Command, InFormat, OutFormat};
use crate::io;
use anyhow::{Result, bail};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Dispatch a parsed CLI invocation.
pub fn run(cli: Cli) -> Result<()> {
    let input = cli.input;
    let out = cli.output;
    match cli.command {
        Command::Validate { file } => validate(file.as_deref(), input),
        Command::Hash { file } => hash(file.as_deref(), input, out.unwrap_or(OutFormat::Json)),
        Command::Diff { files, baseline } => diff(&files, baseline, input, out),
        Command::Canon { file } => canon(file.as_deref(), input),
        Command::Schema => schema(out.unwrap_or(OutFormat::Json)),
    }
}

fn validate(file: Option<&Path>, input: InFormat) -> Result<()> {
    let snapshot = io::read_snapshot(file, input)?;
    match ledvar_core::validate(&snapshot) {
        Ok(()) => io::write_out(&format!("ok: well-formed ({} nodes)\n", snapshot.tree.len()))?,
        Err(e) => bail!("not well-formed: {e}"),
    }
    Ok(())
}

#[derive(Serialize)]
struct NodeHash<'a> {
    path: &'a [String],
    identity_key: String,
    content_hash: String,
}

fn hash(file: Option<&Path>, input: InFormat, out: OutFormat) -> Result<()> {
    // `read_nodes` validates before returning (the whole snapshot, or the bare node) — SPEC §9:
    // never hash ill-formed input.
    let nodes = io::read_nodes(file, input)?;
    let mut rows = Vec::with_capacity(nodes.len());
    for n in &nodes {
        rows.push(NodeHash {
            path: &n.path,
            identity_key: n.identity_key()?,
            content_hash: n.content_hash()?,
        });
    }
    io::write_out(&format!("{}\n", io::encode(&rows, out)?))?;
    Ok(())
}

fn diff(files: &[PathBuf], baseline: bool, input: InFormat, out: Option<OutFormat>) -> Result<()> {
    let (prev, curr) = if baseline {
        if files.len() != 1 {
            bail!(
                "--baseline compares a single <current> snapshot against no previous; pass exactly one file"
            );
        }
        (None, io::read_snapshot(Some(files[0].as_path()), input)?)
    } else {
        if files.len() != 2 {
            bail!("diff needs <previous> <current> (or a single <current> with --baseline)");
        }
        (
            Some(io::read_snapshot(Some(files[0].as_path()), input)?),
            io::read_snapshot(Some(files[1].as_path()), input)?,
        )
    };
    // `ledvar_diff::diff` validates both sides itself — SPEC §9: a diff hashes both
    // sides, and an ill-formed snapshot is never hashed.
    let result = ledvar_diff::diff(prev.as_ref(), &curr)?;
    match out {
        None => io::write_out(&crate::human::render(prev.as_ref(), &result))?,
        Some(format) => io::write_out(&format!("{}\n", io::encode(&result, format)?))?,
    }
    Ok(())
}

fn canon(file: Option<&Path>, input: InFormat) -> Result<()> {
    // `read_nodes` validates before returning — SPEC §9: an ill-formed input is never hashed.
    let nodes = io::read_nodes(file, input)?;
    let mut buf = String::new();
    for node in &nodes {
        buf.push_str(&format!("path      {}\n", node.canonical_path()));
        buf.push_str(&format!("content   {}\n", node.canonical_content()));
        buf.push_str(&format!("identity  {}\n", node.identity_key()?));
        buf.push_str(&format!("content#  {}\n", node.content_hash()?));
        buf.push('\n');
    }
    io::write_out(&buf)?;
    Ok(())
}

const JSON_SCHEMA: &str = include_str!("../schema/ledvar.schema.json");
const PROTO_SCHEMA: &str = include_str!("../schema/ledvar.proto");

fn schema(out: OutFormat) -> Result<()> {
    match out {
        // The schema is a JSON Schema regardless of the data format — there is no separate "YAML
        // schema", so `--out yaml` prints the JSON Schema too (it validates the equivalent YAML).
        OutFormat::Json | OutFormat::Yaml => io::write_out(JSON_SCHEMA)?,
        OutFormat::Proto => io::write_out(PROTO_SCHEMA)?,
        OutFormat::Xml => bail!("an XML schema (XSD) is planned; use `--out json` for the JSON Schema"),
    }
    Ok(())
}
