#![forbid(unsafe_code)]

//! Bucket segregation (`raw/` vs `frm/` vs `recompiled/`), SHA-256 WORM immutability,
//! append-only operation journaling (`ops.jsonl`), auto-classification ingest, and NOR `DRV` extraction helpers.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use panadiga_bench::stream::OpKind;
use panadiga_vault::JournalActor;

use crate::ingest::{ContainerFormat, fingerprint_binary};
use crate::nvram::calculate_hashes;
use crate::re::prewrite_gate::PreWriteGateReport;

use super::manifest::{epoch_secs_now, load_vault_session, save_vault_session};
pub use super::wal::validate_safe_segment;
use super::wal::{VaultWalSession, ensure_not_symlink};
use super::worm::{
    apply_immutable_readonly, rewrite_bucket_sums_manifest, validate_bucket_extension,
};
pub use super::worm::{
    extract_nor_drv_into_vault, extract_nor_drv_into_vault_with_actor,
    remove_dir_all_readonly_safe, session_bucket_dir, verify_vault_session_journal,
};
use super::{StrictWorkflowStep, VaultArtifactRecord, VaultBucket};

/// Persists bytes into `raw/`, `frm/`, or `recompiled/` enforcing WORM read-only immutability,
/// append-only `ops.jsonl` journaling, and `Mn103Vm` pre-write gate checks on `recompiled/`.
pub fn ingest_vault_artifact_with_actor(
    session_dir: &Path,
    source_bytes: &[u8],
    filename: &str,
    bucket: VaultBucket,
    origin: &str,
    emu_gate: Option<&PreWriteGateReport>,
    actor: JournalActor,
) -> Result<VaultArtifactRecord> {
    let clean_name = validate_safe_segment(filename, "artifact filename")?;
    validate_bucket_extension(&clean_name, bucket)?;
    if source_bytes.is_empty() {
        bail!("Cannot ingest empty artifact '{clean_name}' into vault");
    }
    if bucket == VaultBucket::Recompiled && clean_name.eq_ignore_ascii_case("emu_gate_report.json")
    {
        bail!("Vault segregation violation: 'emu_gate_report.json' is a reserved sidecar filename");
    }

    let (_, sha256) = calculate_hashes(source_bytes);
    let emu_verified = match bucket {
        VaultBucket::Recompiled => {
            let gate = emu_gate.with_context(|| {
                format!(
                    "FAIL-CLOSED: Cannot write '{clean_name}' to recompiled/ without PreWriteGateReport"
                )
            })?;
            if !gate.passed || !gate.ipl_untouched || !gate.lethal_mmio_blocked {
                bail!(
                    "FAIL-CLOSED: PreWriteGateReport for '{clean_name}' failed security checks (passed={}, ipl_untouched={}, lethal_mmio_blocked={})",
                    gate.passed,
                    gate.ipl_untouched,
                    gate.lethal_mmio_blocked
                );
            }
            if !gate.artifact_sha256.eq_ignore_ascii_case(&sha256) {
                bail!(
                    "FAIL-CLOSED: Artifact SHA-256 ({sha256}) does not match PreWriteGateReport artifact_sha256 ({})",
                    gate.artifact_sha256
                );
            }
            true
        }
        VaultBucket::Raw | VaultBucket::Frm => emu_gate.is_some_and(|g| g.passed),
    };

    let bucket_dir = session_bucket_dir(session_dir, bucket)?;
    let dst = bucket_dir.join(&clean_name);
    ensure_not_symlink(&dst, "artifact destination")?;

    let rel = format!("{}/{}", bucket.dir_name(), clean_name);
    let clean_origin = origin.trim().to_string();
    let mut meta = BTreeMap::new();
    meta.insert(
        "tool_version".to_string(),
        env!("CARGO_PKG_VERSION").to_string(),
    );
    meta.insert("origin".to_string(), clean_origin.clone());
    meta.insert("bucket".to_string(), bucket.dir_name().to_string());
    meta.insert("size_bytes".to_string(), source_bytes.len().to_string());

    // WAL: acquire exclusive VaultLock BEFORE loading manifest and validating WORM immutability.
    let wal = VaultWalSession::begin(session_dir, actor, OpKind::VaultIngest, &rel, &sha256, meta)?;

    let write_outcome: Result<VaultArtifactRecord> = (|| {
        let mut manifest = load_vault_session(session_dir)?;
        if matches!(bucket, VaultBucket::Raw | VaultBucket::Frm) {
            let existing_rec = match bucket {
                VaultBucket::Raw => manifest.raw_artifacts.iter(),
                VaultBucket::Frm => manifest.frm_artifacts.iter(),
                VaultBucket::Recompiled => [].iter(),
            }
            .find(|r| r.filename.eq_ignore_ascii_case(&clean_name));
            if let Some(prev) = existing_rec
                && !prev.sha256.eq_ignore_ascii_case(&sha256)
            {
                bail!(
                    "Immutable vault artifact conflict for '{}': existing SHA-256 {} differs from {}",
                    prev.filename,
                    prev.sha256,
                    sha256
                );
            }
            if dst.is_file() {
                let existing = fs::read(&dst)?;
                let (_, existing_sha) = calculate_hashes(&existing);
                if existing_sha != sha256 {
                    bail!(
                        "Immutable vault artifact conflict at {}: existing SHA-256 {} differs from {}",
                        dst.display(),
                        existing_sha,
                        sha256
                    );
                }
            }
        }

        if let Some(gate) = emu_gate
            && bucket == VaultBucket::Recompiled
        {
            let report_path = bucket_dir.join("emu_gate_report.json");
            super::wal::write_bytes_atomic(
                &report_path,
                serde_json::to_string_pretty(gate)?.as_bytes(),
                "gate report sidecar",
            )?;
        }

        if !(dst.is_file() && matches!(bucket, VaultBucket::Raw | VaultBucket::Frm)) {
            super::wal::write_bytes_atomic(&dst, source_bytes, "vault artifact")?;
        }
        if matches!(bucket, VaultBucket::Raw | VaultBucket::Frm) {
            apply_immutable_readonly(&dst)?;
        }

        let record = VaultArtifactRecord {
            id: format!("{}:{clean_name}", bucket.dir_name()),
            bucket,
            filename: clean_name.clone(),
            relative_path: rel.clone(),
            size_bytes: source_bytes.len(),
            sha256: sha256.clone(),
            origin: clean_origin,
            created_at_epoch_s: epoch_secs_now(),
            emu_verified,
        };

        let list = match bucket {
            VaultBucket::Raw => &mut manifest.raw_artifacts,
            VaultBucket::Frm => &mut manifest.frm_artifacts,
            VaultBucket::Recompiled => {
                if let Some(gate) = emu_gate {
                    manifest.last_emu_gate = Some(gate.clone());
                }
                &mut manifest.recompiled_artifacts
            }
        };
        list.retain(|r| !r.filename.eq_ignore_ascii_case(&record.filename));
        list.push(record.clone());
        rewrite_bucket_sums_manifest(session_dir, bucket, list)?;

        if matches!(bucket, VaultBucket::Raw | VaultBucket::Frm)
            && !manifest
                .completed_steps
                .contains(&StrictWorkflowStep::CaptureAndBackup)
        {
            manifest
                .completed_steps
                .push(StrictWorkflowStep::CaptureAndBackup);
            if manifest.current_step < StrictWorkflowStep::OrganizeAndRecompile {
                manifest.current_step = StrictWorkflowStep::OrganizeAndRecompile;
            }
        }
        save_vault_session(session_dir, &manifest)?;
        Ok(record)
    })();

    match write_outcome {
        Ok(record) => {
            let _ = wal.commit_ok(&rel, &sha256)?;
            Ok(record)
        }
        Err(err) => {
            wal.abort_err(&err.to_string());
            Err(err)
        }
    }
}

/// Persists bytes into `raw/`, `frm/`, or `recompiled/` under default CLI provenance actor.
pub fn ingest_vault_artifact(
    session_dir: &Path,
    source_bytes: &[u8],
    filename: &str,
    bucket: VaultBucket,
    origin: &str,
    emu_gate: Option<&PreWriteGateReport>,
) -> Result<VaultArtifactRecord> {
    ingest_vault_artifact_with_actor(
        session_dir,
        source_bytes,
        filename,
        bucket,
        origin,
        emu_gate,
        JournalActor::Cli,
    )
}

/// Classifies a local `.bin`/`.FRM` file via [`fingerprint_binary`] and archives an immutable copy with explicit actor provenance.
pub fn auto_classify_and_ingest_file_with_actor(
    session_dir: &Path,
    source_path: &Path,
    bucket_override: Option<VaultBucket>,
    origin: &str,
    emu_gate: Option<&PreWriteGateReport>,
    actor: JournalActor,
) -> Result<VaultArtifactRecord> {
    let bytes = fs::read(source_path)
        .with_context(|| format!("Reading source file {}", source_path.display()))?;
    let name = source_path
        .file_name()
        .and_then(|s| s.to_str())
        .context("Invalid source filename")?;

    let ext_is_frm = Path::new(name)
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("frm"));

    let detected_bucket = bucket_override.unwrap_or_else(|| {
        if ext_is_frm {
            return VaultBucket::Frm;
        }
        let fp = fingerprint_binary(&bytes, name);
        match fp.container {
            ContainerFormat::Sd48B
            | ContainerFormat::Sd64B
            | ContainerFormat::Dvd48B
            | ContainerFormat::Dvd64B => VaultBucket::Frm,
            _ => VaultBucket::Raw,
        }
    });

    ingest_vault_artifact_with_actor(
        session_dir,
        &bytes,
        name,
        detected_bucket,
        origin,
        emu_gate,
        actor,
    )
}

/// Automatically classifies a local `.bin` vs `.FRM` source via [`fingerprint_binary`] and archives a copy into the vault.
pub fn auto_classify_and_ingest_file(
    session_dir: &Path,
    source_path: &Path,
    bucket_override: Option<VaultBucket>,
    origin: &str,
    emu_gate: Option<&PreWriteGateReport>,
) -> Result<VaultArtifactRecord> {
    auto_classify_and_ingest_file_with_actor(
        session_dir,
        source_path,
        bucket_override,
        origin,
        emu_gate,
        JournalActor::Cli,
    )
}
