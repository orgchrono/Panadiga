//! Panasonic Service Manual & Schematic PDF Search Engine
//!
//! Fast indexing and technical keyword lookup across all official Panasonic DMR-EH55
//! service manuals, operating guides, and schematics.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

use anyhow::Result;
use lopdf::Document;

/// Default diagnostic keywords looked up in service manuals.
pub const DEFAULT_MANUAL_SEARCH_TERMS: &[&str] = &[
    "S29JL064",
    "P7501",
    "MN103",
    "Q7510",
    "Q7514",
    "IC1506",
    "P59001",
    "IC5001",
    "IC5002",
    "FIRMWARE",
    "FLASH",
    "UPDATE",
    "SELF-CHECK",
    "U99",
    "HDD FORMAT",
    "SERVICE MODE",
    "RAM DISK",
    "EEPROM",
    "NVRAM",
    "VEP79138",
    "D_RESET",
];

/// Result of searching a single PDF document.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PdfSearchResult {
    pub file_name: String,
    pub file_path: String,
    pub total_pages: usize,
    pub matches: BTreeMap<String, Vec<u32>>,
}

/// Loads the curated relative `.pdf` paths cataloged in `manuals_root/README.md` (lowercase, `/` separators).
pub fn load_curated_manual_set(manuals_root: &Path) -> Option<HashSet<String>> {
    let content = fs::read_to_string(manuals_root.join("README.md")).ok()?;
    let mut set = HashSet::new();
    for (idx, part) in content.split('`').enumerate() {
        if idx % 2 == 1 {
            let trimmed = part.trim().replace('\\', "/");
            if trimmed.to_ascii_lowercase().ends_with(".pdf") && trimmed.contains('/') {
                set.insert(trimmed.to_ascii_lowercase());
            }
        }
    }
    if set.is_empty() { None } else { Some(set) }
}

/// Checks whether `pdf_path` belongs to `manuals_root` and, if so, whether it is listed in `curated`.
pub fn check_curated_if_under(
    manuals_root: &Path,
    pdf_path: &Path,
    curated: &HashSet<String>,
) -> Option<bool> {
    if let Ok(rel) = pdf_path.strip_prefix(manuals_root) {
        let key = rel
            .to_string_lossy()
            .replace('\\', "/")
            .to_ascii_lowercase();
        return Some(curated.contains(&key));
    }
    if let (Ok(canon_root), Ok(canon_pdf)) =
        (fs::canonicalize(manuals_root), fs::canonicalize(pdf_path))
        && let Ok(rel) = canon_pdf.strip_prefix(&canon_root)
    {
        let key = rel
            .to_string_lossy()
            .replace('\\', "/")
            .to_ascii_lowercase();
        return Some(curated.contains(&key));
    }
    None
}

/// Returns `true` when `pdf_path` is listed in the curated catalog of `manuals_root` (or if no catalog exists).
pub fn is_curated_manual_pdf(
    manuals_root: &Path,
    pdf_path: &Path,
    curated: Option<&HashSet<String>>,
) -> bool {
    match curated {
        Some(set) => check_curated_if_under(manuals_root, pdf_path, set).unwrap_or(false),
        None => true,
    }
}

fn find_curated_manuals_root(dir: &Path) -> Option<(std::path::PathBuf, HashSet<String>)> {
    if let Some(set) = load_curated_manual_set(dir) {
        return Some((dir.to_path_buf(), set));
    }
    for anc in dir.ancestors().skip(1) {
        if anc.file_name().and_then(|s| s.to_str()) == Some("manuals_and_schematics")
            && let Some(set) = load_curated_manual_set(anc)
        {
            return Some((anc.to_path_buf(), set));
        }
    }
    None
}

fn collect_pdf_files(
    dir: &Path,
    filter: Option<&str>,
    curated_ctx: Option<&(std::path::PathBuf, HashSet<String>)>,
    files: &mut Vec<std::path::PathBuf>,
) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    let mut entries: Vec<_> = fs::read_dir(dir)?.filter_map(|e| e.ok()).collect();
    entries.sort_by_key(|e| e.path());

    for entry in entries {
        let p = entry.path();
        if p.is_dir() {
            collect_pdf_files(&p, filter, curated_ctx, files)?;
        } else if p.is_file()
            && let Some(ext) = p.extension()
            && ext.to_string_lossy().eq_ignore_ascii_case("pdf")
        {
            if let Some((root, curated)) = curated_ctx
                && !is_curated_manual_pdf(root, &p, Some(curated))
            {
                continue;
            }
            if let Some(filt) = filter {
                let path_str = p.to_string_lossy().to_lowercase();
                let norm_path = path_str.replace('_', "-");
                let norm_filt = filt.to_lowercase().replace('_', "-");
                if !path_str.contains(&filt.to_lowercase()) && !norm_path.contains(&norm_filt) {
                    continue;
                }
            }
            files.push(p);
        }
    }
    Ok(())
}

/// Lists all PDF manuals discovered recursively in `dir` matching optional filename filter.
pub fn list_pdf_files(dir: &Path, filter: Option<&str>) -> Result<Vec<std::path::PathBuf>> {
    let curated_ctx = find_curated_manuals_root(dir);
    let mut files = Vec::new();
    collect_pdf_files(dir, filter, curated_ctx.as_ref(), &mut files)?;
    Ok(files)
}

/// Counts total PDF manuals discovered recursively in `dir`.
pub fn count_pdf_files(dir: &Path) -> usize {
    list_pdf_files(dir, None).map(|f| f.len()).unwrap_or(0)
}

/// Searches all PDFs in a directory (recursively) for specific terms.
pub fn search_manuals(
    manuals_dir: &Path,
    custom_terms: Option<Vec<String>>,
    filter_filename: Option<&str>,
) -> Result<Vec<PdfSearchResult>> {
    let terms: Vec<String> = match custom_terms {
        Some(t) if !t.is_empty() => t,
        _ => DEFAULT_MANUAL_SEARCH_TERMS
            .iter()
            .map(|s| s.to_string())
            .collect(),
    };

    log_println!(
        "================================================================================"
    );
    log_println!(" PANASONIC DMR-EH55 SERVICE MANUALS & SCHEMATICS INDEXER");
    log_println!(
        "================================================================================"
    );
    log_println!(" Directory : {}", manuals_dir.display());
    log_println!(" Terms     : {}", terms.join(", "));
    log_println!(
        "--------------------------------------------------------------------------------"
    );

    if !manuals_dir.exists() {
        anyhow::bail!("Manuals directory not found: {}", manuals_dir.display());
    }

    let mut pdf_files = list_pdf_files(manuals_dir, filter_filename)?;
    pdf_files.sort();

    if pdf_files.is_empty() {
        log_println!(
            "[!] No PDF documents matched the criteria in {}",
            manuals_dir.display()
        );
        return Ok(Vec::new());
    }

    let mut all_results = Vec::new();

    for pdf_path in &pdf_files {
        let file_name = pdf_path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| pdf_path.to_string_lossy().into_owned());
        log_println!("\n[*] Indexing PDF: {}", file_name);

        let doc = match Document::load(pdf_path) {
            Ok(d) => d,
            Err(e) => {
                log_println!("    [!] Could not parse PDF: {}", e);
                continue;
            }
        };

        let pages = doc.get_pages();
        let total_pages = pages.len();
        log_println!("    Total Pages: {}", total_pages);

        let mut term_matches: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        for t in &terms {
            term_matches.insert(t.clone(), Vec::new());
        }

        for &page_num in pages.keys() {
            if let Ok(text) = doc.extract_text(&[page_num]) {
                let text_upper = text.to_uppercase();
                for t in &terms {
                    let term_upper = t.to_uppercase();
                    if text_upper.contains(&term_upper)
                        && let Some(hits) = term_matches.get_mut(t)
                    {
                        hits.push(page_num);
                    }
                }
            }
        }

        let mut found_count = 0;
        for (t, pages_found) in &term_matches {
            if !pages_found.is_empty() {
                found_count += 1;
                let preview: Vec<String> =
                    pages_found.iter().take(10).map(|p| p.to_string()).collect();
                let more = if pages_found.len() > 10 { "..." } else { "" };
                log_println!(
                    "    [{}] {} occurrences on pages: {}{}",
                    t,
                    pages_found.len(),
                    preview.join(", "),
                    more
                );
            }
        }

        if found_count == 0 {
            log_println!("    (No target terms found in text stream)");
        }

        all_results.push(PdfSearchResult {
            file_name,
            file_path: pdf_path.to_string_lossy().to_string(),
            total_pages,
            matches: term_matches,
        });
    }

    log_println!(
        "\n================================================================================"
    );
    Ok(all_results)
}
