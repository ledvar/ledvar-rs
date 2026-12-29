//! Reading input and writing output, in selectable formats — **input and output
//! are independent axes** (read JSON, write YAML, etc.).
//!
//! Dispatch is generic over serde's `Serialize`/`Deserialize` (the de-facto trait
//! abstraction for this in Rust), so adding a format is one match arm and any
//! value type works. JSON is always available; **YAML is opt-in behind the `yaml`
//! Cargo feature** (with the feature it uses `serde-saphyr`, a pure-Rust YAML
//! library; without it, nothing YAML-related is linked). XML and
//! proto are slotted in but not yet wired (the model does not map 1:1 to XML, and proto
//! needs the compiled schema).

use crate::cli::{InFormat, OutFormat};
use anyhow::{Context, Result, bail};
use ledvar_core::{Node, Snapshot};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;

/// Write `s` to stdout, returning the io error instead of panicking the way `print!`/`println!` do.
/// This lets a closed downstream pipe (`… | head`) surface as an `io::ErrorKind::BrokenPipe` that
/// `main` turns into a clean exit, rather than a panic on the first short read.
pub fn write_out(s: &str) -> std::io::Result<()> {
    std::io::stdout().write_all(s.as_bytes())
}

/// Read a full snapshot (used by `validate` and `diff`).
pub fn read_snapshot(input: Option<&Path>, format: InFormat) -> Result<Snapshot> {
    let (bytes, format) = read(input, format)?;
    decode(&bytes, format)
}

/// Read either a snapshot (returning its nodes) or a single bare node (used by
/// `hash` and `canon`, so you can inspect one node directly).
pub fn read_nodes(input: Option<&Path>, format: InFormat) -> Result<Vec<Node>> {
    let (bytes, format) = read(input, format)?;
    if let Ok(snapshot) = decode::<Snapshot>(&bytes, format) {
        // SPEC §9/§11: an implementation MUST NOT hash an ill-formed Snapshot. A full snapshot must
        // pass EVERY rule (version, MAJOR/MINOR, unique paths — not just per-node), so validate the
        // whole thing here, before any hash is computed by `hash`/`canon`.
        ledvar_core::validate(&snapshot)?;
        return Ok(snapshot.tree);
    }
    if let Ok(node) = decode::<Node>(&bytes, format) {
        // A bare node has no snapshot-level rules; check its own well-formedness before hashing.
        ledvar_core::validate_node(&node, 0)?;
        return Ok(vec![node]);
    }
    // Matched neither shape. Distinguish MALFORMED input (a stray comma, bad syntax) from well-formed
    // input that just isn't a snapshot or node — otherwise a syntax error is hidden behind the generic
    // "expected a snapshot or a single node". Re-parse as a free-form value: if that also fails, the
    // input is malformed and we surface that real error; if it parses, the shape is simply wrong.
    match decode::<serde_json::Value>(&bytes, format) {
        Err(e) => Err(e).context("could not parse the input as a snapshot or a single node"),
        Ok(_) => bail!("expected a snapshot or a single node, but the input is neither"),
    }
}

/// Serialize any value to the chosen output format.
pub fn encode<T: Serialize>(value: &T, format: OutFormat) -> Result<String> {
    match format {
        OutFormat::Json => serde_json::to_string_pretty(value).context("encoding JSON"),
        OutFormat::Yaml => encode_yaml(value),
        other => bail!(unsupported_out(other)),
    }
}

fn decode<T: DeserializeOwned>(bytes: &[u8], format: InFormat) -> Result<T> {
    match format {
        InFormat::Json | InFormat::Auto => serde_json::from_slice(bytes).context("parsing JSON"),
        InFormat::Yaml => decode_yaml(bytes),
        other => bail!(unsupported_in(other)),
    }
}

#[cfg(feature = "yaml")]
fn encode_yaml<T: Serialize>(value: &T) -> Result<String> {
    serde_saphyr::to_string(value).context("encoding YAML")
}

#[cfg(feature = "yaml")]
fn decode_yaml<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    // The reader is told to transform nothing. Every value in the protocol is a string (SPEC §4.4)
    // and a value that changes on the way in changes its hash, so each option below switches off
    // something the YAML library would otherwise do on its own:
    //
    // - `null_as_string`: a plain `null` or `~` is read as that text, not refused — the README
    //   promises that plain scalars arrive as raw text (`0600` stays `"0600"`, `null` stays `"null"`).
    // - `ignore_binary_tag_for_string`: a `!!binary` value keeps its base64 text; it is not decoded.
    // - `merge_keys`: `<<` is an ordinary key, not an instruction to copy another mapping in.
    // - `allow_numeric_underscores`: `1_000` is not a way to write the integer 1000.
    // - `with_snippet`: an error names the line and the column and never echoes the input back,
    //   which may be data the caller did not mean to print.
    //
    // The library also caps how *large* a document may be — how many events, how many nodes, how
    // many bytes of scalar text — at defaults meant for configuration files, which a snapshot of a
    // few tens of thousands of nodes already exceeds. Size is not an attack here: the input is a
    // file the caller chose, already in memory, and JSON input has no such cap. So the three size
    // caps are lifted, and every cap that guards against *amplification* stays at its default: the
    // nesting depth, and the alias and anchor limits that stop an alias bomb.
    let mut budget = serde_saphyr::Budget::default();
    budget.max_events = usize::MAX;
    budget.max_nodes = usize::MAX;
    budget.max_total_scalar_bytes = usize::MAX;
    let options = serde_saphyr::options! {
        null_as_string: true,
        ignore_binary_tag_for_string: true,
        merge_keys: serde_saphyr::MergeKeyPolicy::AsOrdinary,
        allow_numeric_underscores: false,
        with_snippet: false,
        budget: Some(budget),
    };
    serde_saphyr::from_slice_with_options(bytes, options).map_err(yaml_error)
}

/// Turns the YAML library's error into this tool's, keeping the promise that an error never echoes
/// the input. The library's messages name a position and a kind of problem — except for a duplicate
/// key, where it quotes the key itself, and a key in `content` is an attribute name: data. That one
/// is reworded here, without the key and without the library's advice about its own options.
#[cfg(feature = "yaml")]
fn yaml_error(error: serde_saphyr::Error) -> anyhow::Error {
    if let serde_saphyr::Error::DuplicateMappingKey { location, .. } = error.original_error() {
        return anyhow::anyhow!(
            "{YAML_PARSE_CONTEXT}: duplicate mapping key at line {}, column {}",
            location.line(),
            location.column()
        );
    }
    anyhow::Error::new(error).context(YAML_PARSE_CONTEXT)
}

/// What every YAML reading error starts with.
#[cfg(feature = "yaml")]
const YAML_PARSE_CONTEXT: &str = "parsing YAML";

#[cfg(not(feature = "yaml"))]
fn encode_yaml<T: Serialize>(_value: &T) -> Result<String> {
    bail!(yaml_disabled())
}

#[cfg(not(feature = "yaml"))]
fn decode_yaml<T: DeserializeOwned>(_bytes: &[u8]) -> Result<T> {
    bail!(yaml_disabled())
}

/// Message shown when YAML is requested but not compiled in.
#[cfg(not(feature = "yaml"))]
fn yaml_disabled() -> String {
    "YAML support is not compiled in — the default build is JSON-only. Rebuild with \
     `--features yaml` to enable it (pulls the optional serde-saphyr dependency)."
        .to_string()
}

/// Read the raw bytes and resolve the concrete input format (extension-detecting `Auto`).
fn read(input: Option<&Path>, format: InFormat) -> Result<(Vec<u8>, InFormat)> {
    let (bytes, path) = match input {
        Some(p) if p.as_os_str() == "-" => (read_stdin()?, None),
        Some(p) => (
            fs::read(p).with_context(|| format!("reading {}", p.display()))?,
            Some(p),
        ),
        None => (read_stdin()?, None),
    };
    Ok((bytes, resolve(format, path)))
}

fn read_stdin() -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    std::io::stdin().read_to_end(&mut buf).context("reading stdin")?;
    Ok(buf)
}

fn resolve(format: InFormat, path: Option<&Path>) -> InFormat {
    match format {
        InFormat::Auto => match path.and_then(|p| p.extension()).and_then(|e| e.to_str()) {
            Some("yaml" | "yml") => InFormat::Yaml,
            Some("xml") => InFormat::Xml,
            Some("textproto" | "pb") => InFormat::Proto,
            _ => InFormat::Json,
        },
        other => other,
    }
}

fn unsupported_in(format: InFormat) -> String {
    format!(
        "input format `{format:?}` is not implemented yet — v0.1 reads JSON (and YAML with `--features yaml`); XML/proto are planned"
    )
}

fn unsupported_out(format: OutFormat) -> String {
    format!(
        "output format `{format:?}` is not implemented yet — v0.1 writes JSON (and YAML with `--features yaml`); XML/proto are planned"
    )
}
