//! Panasonic DMR-EH55 DIGA Suite - Cryptanalysis & Manuals IPC Commands
//!
//! Single Responsibility: Tauri IPC command dispatchers for PANA_DVD.FRM 64-bit ECB
//! cryptanalysis, TOC inspection, KPA codebook generation, and PDF manual search.

use std::path::Path;

use super::constants::{
    BYTES_PER_KIB_F64, BYTES_PER_MIB_F64, CANDIDATE_FRM_CONTAINER_PATHS,
    DEFAULT_FRM_CONTAINER_PATH, DEFAULT_FRM_ENTROPY_TOP_N, DEFAULT_MANUAL_FALLBACK_NAME,
    DEFAULT_MANUAL_SEARCH_TERM,
};
use super::dto::{
    CodebookReport, FrmEntropyReport, FrmTocDumpReport, ManualSearchResult, resolve_candidate,
};
use super::error::{IpcResult, PanadigaIpcError};

/// Performs Shannon entropy calculation, cipher frequency analysis, and ECB leak detection.
#[tauri::command]
pub fn analyze_frm_command(frm_path: String) -> IpcResult<FrmEntropyReport> {
    let safe_frm = crate::commands::frm_pack::resolve_safe_read_path(&frm_path)?;
    let hdd_candidates: Vec<&Path> = panadiga_core::constants::CANDIDATE_HDD_RAW_BACKUP_PATHS
        .iter()
        .map(Path::new)
        .collect();
    let hdd_path = hdd_candidates.iter().find(|p| p.exists()).copied();

    panadiga_core::crypto::analyze_frm_container(
        &safe_frm,
        hdd_path,
        DEFAULT_FRM_ENTROPY_TOP_N,
        None,
    )
    .map_err(PanadigaIpcError::from)
}

/// Dumps and validates the Table of Contents (TOC) descriptors in PANA_DVD.FRM.
#[tauri::command]
pub fn dump_frm_toc_command(frm_path: String) -> IpcResult<FrmTocDumpReport> {
    let safe_frm = crate::commands::frm_pack::resolve_safe_read_path(&frm_path)?;
    panadiga_core::crypto::read_and_analyze_frm_toc(&safe_frm).map_err(PanadigaIpcError::from)
}

/// Computes the 64-bit ECB Known-Plaintext Attack (KPA) codebook dictionary.
#[tauri::command]
pub fn get_frm_codebook_command(
    frm_path: String,
    hdd_path: Option<String>,
) -> IpcResult<CodebookReport> {
    let safe_frm = crate::commands::frm_pack::resolve_safe_read_path(&frm_path)?;
    let safe_hdd = hdd_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(crate::commands::frm_pack::resolve_safe_read_path)
        .transpose()?;
    panadiga_core::crypto::print_codebook(&safe_frm, safe_hdd.as_deref(), None)
        .map_err(PanadigaIpcError::from)
}

/// Searches official Panasonic DMR-EH55 service manuals and schematics for technical terms.
#[tauri::command]
pub fn search_manuals_command(term: String) -> IpcResult<Vec<ManualSearchResult>> {
    let fallback_dir = panadiga_core::constants::find_workspace_subdir(
        panadiga_core::constants::DEFAULT_MANUALS_DIR,
    );
    let candidate_dirs: Vec<&Path> = panadiga_core::constants::CANDIDATE_MANUALS_DIRS
        .iter()
        .map(Path::new)
        .collect();
    let resolved_dir = candidate_dirs
        .into_iter()
        .find(|p| p.is_dir())
        .map(Path::to_path_buf)
        .or(fallback_dir)
        .ok_or_else(|| {
            PanadigaIpcError::io("Diretório 'manuals_and_schematics' não encontrado.")
        })?;
    panadiga_core::manuals::search_manuals(&resolved_dir, Some(vec![term]), None)
        .map_err(PanadigaIpcError::from)
}

#[tauri::command]
pub fn list_service_manuals() -> IpcResult<Vec<super::dto::ServiceManualCatalogItemDto>> {
    let manuals_dir = panadiga_core::constants::find_workspace_subdir(
        panadiga_core::constants::DEFAULT_MANUALS_DIR,
    )
    .ok_or_else(|| PanadigaIpcError::io("Diretório 'manuals_and_schematics' não encontrado."))?;
    let root = panadiga_core::constants::resolve_workspace_root();
    let pdfs = panadiga_core::manuals::list_pdf_files(&manuals_dir, None)?;
    let mut items = Vec::with_capacity(pdfs.len());
    for p in pdfs {
        let size_bytes = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        let formatted_size = if size_bytes >= BYTES_PER_MIB_F64 as u64 {
            format!("{:.2} MB", size_bytes as f64 / BYTES_PER_MIB_F64)
        } else {
            format!("{:.1} KB", size_bytes as f64 / BYTES_PER_KIB_F64)
        };
        let file_name = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(DEFAULT_MANUAL_FALLBACK_NAME)
            .to_string();
        let relative_path = p
            .strip_prefix(&root)
            .unwrap_or(&p)
            .to_string_lossy()
            .replace('\\', "/");
        items.push(super::dto::ServiceManualCatalogItemDto {
            file_name,
            relative_path,
            size_bytes,
            formatted_size,
        });
    }
    Ok(items)
}

fn resolve_frm_input_path(frm_path: Option<String>) -> String {
    if let Some(raw) = frm_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        let nested = format!("firmware_and_images/{}", raw);
        return resolve_candidate(&[&raw, &nested], &raw);
    }
    resolve_candidate(CANDIDATE_FRM_CONTAINER_PATHS, DEFAULT_FRM_CONTAINER_PATH)
}

/// Frontend `analyze_frm` command.
#[tauri::command]
pub fn analyze_frm(frm_path: Option<String>) -> IpcResult<FrmEntropyReport> {
    analyze_frm_command(resolve_frm_input_path(frm_path))
}

/// Frontend `dump_frm_toc` command.
#[tauri::command]
pub fn dump_frm_toc(frm_path: Option<String>) -> IpcResult<FrmTocDumpReport> {
    dump_frm_toc_command(resolve_frm_input_path(frm_path))
}

/// Frontend `get_codebook` command.
#[tauri::command]
pub fn get_codebook(
    frm_path: Option<String>,
    hdd_path: Option<String>,
) -> IpcResult<CodebookReport> {
    get_frm_codebook_command(resolve_frm_input_path(frm_path), hdd_path)
}

/// Frontend `search_manuals` command accepting either `query` or `term`.
#[tauri::command]
pub fn search_manuals(
    query: Option<String>,
    term: Option<String>,
) -> IpcResult<Vec<ManualSearchResult>> {
    let q = query
        .or(term)
        .unwrap_or_else(|| DEFAULT_MANUAL_SEARCH_TERM.to_string());
    search_manuals_command(q)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frm_ipc_commands_reject_path_traversal() {
        assert!(analyze_frm_command("../outside.frm".into()).is_err());
        assert!(dump_frm_toc_command("../outside.frm".into()).is_err());
        assert!(get_frm_codebook_command("../outside.frm".into(), None).is_err());
        assert!(
            get_frm_codebook_command(
                "firmware_and_images/PANA_DVD.FRM".into(),
                Some("../../outside_hdd.bin".into())
            )
            .is_err()
        );
    }
}
