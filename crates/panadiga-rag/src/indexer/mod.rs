//! Hierarchical multi-modal corpus indexer (Markdown docs, Service Manual PDFs, Source Code & Ghidra).

pub mod bm25;
pub mod code;
pub mod markdown;
pub mod pdf;
pub mod ssot_atlas;
pub mod symbols;
pub mod tokenizer;
pub mod vector;
mod visual;

pub use bm25::BM25Index;
pub use tokenizer::{STOPWORDS, technical_tokenize};
pub use vector::VectorIndex;

use panadiga_core::constants::resolve_workspace_root;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::guardrails::QueryGuard;
use super::models::{Chunk, SubsystemType};

enum IndexedBucket {
    Markdown(Vec<Chunk>),
    Pdf {
        chunks: Vec<Chunk>,
        cache_update: Option<(String, u64, u64)>,
    },
    Code(Vec<Chunk>),
    Ghidra(Vec<Chunk>),
    Symbols(Vec<Chunk>),
    Skipped,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CorpusIndexStats {
    pub total_chunks: usize,
    pub markdown_chunks: usize,
    pub pdf_chunks: usize,
    pub pdf_files_indexed: usize,
    pub code_chunks: usize,
    pub ghidra_chunks: usize,
    #[serde(default)]
    pub symbol_chunks: usize,
    pub vocab_size: usize,
    pub corpus_root: String,
}

pub struct HierarchicalIndexer {
    pub guard: QueryGuard,
    pub chunks: Vec<Chunk>,
    pub bm25: BM25Index,
    pub vector: VectorIndex,
    pub stats: CorpusIndexStats,
}

impl Default for HierarchicalIndexer {
    fn default() -> Self {
        Self::new()
    }
}

impl HierarchicalIndexer {
    pub fn new() -> Self {
        Self {
            guard: QueryGuard::new(),
            chunks: Vec::new(),
            bm25: BM25Index::default(),
            vector: VectorIndex::default(),
            stats: CorpusIndexStats::default(),
        }
    }

    pub fn corpus_stats(&self) -> CorpusIndexStats {
        let mut stats = self.stats.clone();
        stats.total_chunks = self.chunks.len();
        stats.vocab_size = self.vector.vocab.len();
        stats
    }

    pub fn determine_subsystem(&self, file_path: &Path, content: &str) -> SubsystemType {
        visual::classify_subsystem(file_path, content)
    }

    pub fn chunk_markdown_file(&self, file_path: &Path) -> Vec<Chunk> {
        let Some(content) = markdown::read_bounded_markdown(file_path) else {
            return Vec::new();
        };
        let subsystem = self.determine_subsystem(file_path, &content);
        markdown::chunk_markdown_content(&self.guard, subsystem, file_path, &content)
    }

    pub fn build_index_from_directories(&mut self, directories: Option<&[PathBuf]>) -> usize {
        let root = resolve_workspace_root();
        self.stats = CorpusIndexStats {
            corpus_root: root.to_string_lossy().to_string(),
            ..Default::default()
        };

        let mut seen_canonical = HashSet::new();
        let mut candidate_files = Vec::new();

        if let Some(custom_dirs) = directories {
            for d in custom_dirs {
                Self::collect_entry(d, &mut seen_canonical, &mut candidate_files);
            }
        } else {
            let default_entries = [
                root.join("docs"),
                root.join("manuals_and_schematics"),
                root.join("firmware").join("picofw"),
                root.join("firmware").join("digaos"),
                root.join("tools").join("ghidra"),
                root.join("profiles").join("symbols"),
                root.join("profiles").join("traps"),
                root.join("profiles").join("forensic_atlas"),
                root.join("profiles").join("firmware_trains"),
                root.join("profiles").join("models"),
                root.join("profiles").join("boards"),
                root.join("profiles").join("flash_chips"),
                root.join("profiles").join("socs"),
                root.join("profiles").join("nor_layouts"),
                root.join(".agents").join("skills"),
                root.join("crates"),
                root.join("apps")
                    .join("desktop")
                    .join("src-tauri")
                    .join("src"),
                root.join("apps").join("desktop").join("src"),
                root.join("scripts").join("re"),
                root.join("scripts").join("bench"),
                root.join("AGENTS.md"),
                root.join("README.md"),
            ];
            for entry in &default_entries {
                Self::collect_entry(entry, &mut seen_canonical, &mut candidate_files);
            }
        }

        let manuals_root = root.join("manuals_and_schematics");
        let curated_manuals = panadiga_core::manuals::load_curated_manual_set(&manuals_root);
        let mut pdf_cache = pdf::PdfDiskCache::load();
        let per_file: Vec<IndexedBucket> = candidate_files
            .par_iter()
            .map(|path| {
                self.index_single_file(path, &pdf_cache, &manuals_root, curated_manuals.as_ref())
            })
            .collect();

        let mut all_chunks = Vec::new();
        for bucket in per_file {
            match bucket {
                IndexedBucket::Markdown(added) => {
                    self.stats.markdown_chunks += added.len();
                    all_chunks.extend(added);
                }
                IndexedBucket::Pdf {
                    chunks: added,
                    cache_update,
                } => {
                    if let Some((key, len, mtime)) = cache_update {
                        pdf_cache.insert(key, len, mtime, added.clone());
                    }
                    if !added.is_empty() {
                        self.stats.pdf_files_indexed += 1;
                        self.stats.pdf_chunks += added.len();
                        all_chunks.extend(added);
                    }
                }
                IndexedBucket::Code(added) => {
                    self.stats.code_chunks += added.len();
                    all_chunks.extend(added);
                }
                IndexedBucket::Ghidra(added) => {
                    self.stats.ghidra_chunks += added.len();
                    all_chunks.extend(added);
                }
                IndexedBucket::Symbols(added) => {
                    self.stats.symbol_chunks += added.len();
                    all_chunks.extend(added);
                }
                IndexedBucket::Skipped => {}
            }
        }

        pdf_cache.flush_if_dirty();
        self.chunks = all_chunks;
        self.reindex_models();
        self.chunks.len()
    }

    fn collect_entry(
        entry: &Path,
        seen_canonical: &mut HashSet<PathBuf>,
        files: &mut Vec<PathBuf>,
    ) {
        let Ok(meta) = fs::symlink_metadata(entry) else {
            return;
        };
        if meta.file_type().is_symlink() {
            return;
        }
        if let Ok(canon) = fs::canonicalize(entry)
            && !seen_canonical.insert(canon)
        {
            return;
        }
        if meta.is_file() {
            files.push(entry.to_path_buf());
        } else if meta.is_dir() {
            Self::collect_recursive(entry, seen_canonical, files, 0);
        }
    }

    fn should_index_pdf(
        path: &Path,
        default_manuals_root: &Path,
        default_curated: Option<&HashSet<String>>,
    ) -> bool {
        if let Some(curated) = default_curated
            && let Some(in_catalog) =
                panadiga_core::manuals::check_curated_if_under(default_manuals_root, path, curated)
        {
            return in_catalog;
        }
        for anc in path.ancestors().skip(1) {
            if anc.file_name().and_then(|s| s.to_str()) == Some("manuals_and_schematics")
                && let Some(curated) = panadiga_core::manuals::load_curated_manual_set(anc)
            {
                return panadiga_core::manuals::is_curated_manual_pdf(anc, path, Some(&curated));
            }
        }
        true
    }

    fn index_single_file(
        &self,
        path: &Path,
        pdf_cache: &pdf::PdfDiskCache,
        default_manuals_root: &Path,
        default_curated: Option<&HashSet<String>>,
    ) -> IndexedBucket {
        let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        let path_lower = path.to_string_lossy().to_lowercase();

        if fname.starts_with("AI_GUIDELINES") || fname.starts_with("AUDIT_DOSSIER") {
            return IndexedBucket::Skipped;
        }

        if fname.ends_with(".md") || fname.ends_with(".txt") {
            IndexedBucket::Markdown(self.chunk_markdown_file(path))
        } else if fname == "visual_manifest.json" {
            IndexedBucket::Markdown(self.chunk_visual_manifest(path))
        } else if fname.ends_with(".json")
            && (path_lower.contains("\\symbols\\") || path_lower.contains("/symbols/"))
        {
            IndexedBucket::Symbols(symbols::chunk_symbol_index(&self.guard, path))
        } else if matches!(
            fname,
            "geometry_and_binary_traps.json"
                | "firmware_forensic_atlas.json"
                | "ghidra_binary_maps.json"
        ) || (fname.ends_with(".json")
            && (path_lower.contains("\\firmware_trains\\")
                || path_lower.contains("/firmware_trains/")))
        {
            IndexedBucket::Symbols(ssot_atlas::chunk_ssot_traps_or_atlas(&self.guard, path))
        } else if fname.ends_with(".json")
            && !path_lower.contains("\\staging\\")
            && !path_lower.contains("/staging/")
            && !path_lower.contains("\\schema\\")
            && !path_lower.contains("/schema/")
            && ["models", "boards", "flash_chips", "socs", "nor_layouts"]
                .iter()
                .any(|dir| {
                    path_lower.contains(&format!("\\{dir}\\"))
                        || path_lower.contains(&format!("/{dir}/"))
                })
        {
            IndexedBucket::Symbols(ssot_atlas::chunk_profile_json(&self.guard, path))
        } else if fname.to_lowercase().ends_with(".pdf") {
            if !Self::should_index_pdf(path, default_manuals_root, default_curated) {
                return IndexedBucket::Skipped;
            }
            let subsystem = self.determine_subsystem(path, "");
            let parsed = pdf::chunk_pdf_file(&self.guard, subsystem, path, pdf_cache);
            IndexedBucket::Pdf {
                chunks: parsed.chunks,
                cache_update: parsed.cache_update,
            }
        } else if code::is_supported_source_file(path)
            && !path_lower.contains("\\tests\\")
            && !path_lower.contains("/tests/")
        {
            let subsystem = self.determine_subsystem(path, "");
            let added = code::chunk_source_file(&self.guard, subsystem, path);
            if path_lower.contains("ghidra") {
                IndexedBucket::Ghidra(added)
            } else {
                IndexedBucket::Code(added)
            }
        } else {
            IndexedBucket::Skipped
        }
    }

    fn reindex_models(&mut self) {
        let doc_refs: Vec<&[String]> = self.chunks.iter().map(|c| c.tokens.as_slice()).collect();
        let bm25 = &mut self.bm25;
        let vector = &mut self.vector;
        rayon::join(|| bm25.fit(&doc_refs), || vector.fit(&doc_refs));
        self.stats.total_chunks = self.chunks.len();
        self.stats.vocab_size = self.vector.vocab.len();
    }

    fn collect_recursive(
        dir: &Path,
        seen_canonical: &mut HashSet<PathBuf>,
        files: &mut Vec<PathBuf>,
        depth: usize,
    ) {
        const MAX_INDEXER_DEPTH: usize = 32;
        if depth > MAX_INDEXER_DEPTH {
            return;
        }
        let dir_name = dir.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if matches!(
            dir_name,
            "target"
                | "node_modules"
                | "dist"
                | ".git"
                | "tests"
                | "test"
                | "mocks"
                | "fixtures"
                | "e2e"
                | "__pycache__"
        ) {
            return;
        }

        if let Ok(entries) = fs::read_dir(dir) {
            let mut entries_vec: Vec<(PathBuf, fs::FileType)> = entries
                .flatten()
                .filter_map(|e| e.file_type().ok().map(|ft| (e.path(), ft)))
                .collect();
            entries_vec.sort_by(|a, b| a.0.cmp(&b.0));

            for (path, ft) in entries_vec {
                if ft.is_symlink() {
                    continue;
                }
                if ft.is_dir() {
                    if let Ok(canon) = fs::canonicalize(&path)
                        && !seen_canonical.insert(canon)
                    {
                        continue;
                    }
                    Self::collect_recursive(&path, seen_canonical, files, depth + 1);
                } else if ft.is_file() {
                    files.push(path);
                }
            }
        }
    }

    /// Indexes curated DMR-EH55 schematic & PCB PNG metadata from `docs/assets/visual_manifest.json`.
    fn chunk_visual_manifest(&self, path: &Path) -> Vec<Chunk> {
        visual::chunk_visual_manifest(&self.guard, path)
    }

    pub fn add_custom_chunks(&mut self, chunks: Vec<Chunk>) {
        self.chunks.extend(chunks);
        self.reindex_models();
    }
}
