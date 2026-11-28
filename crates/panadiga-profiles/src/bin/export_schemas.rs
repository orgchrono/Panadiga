#![deny(unsafe_code)]

//! Standalone SSOT JSON Schema generator binary (breaks compile-time build.rs bootstrap cycle).

use std::env;
use std::path::PathBuf;

use anyhow::Result;

fn main() -> Result<()> {
    let out_dir = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("profiles/schema"));
    let count = panadiga_profiles::export_schemas_to_dir(&out_dir)?;
    assert!(count > 0, "must export at least one schema");
    Ok(())
}
