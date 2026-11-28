#![deny(unsafe_code)]

//! Core data contracts for the Panadiga deterministic Firmware Symbol & Callers Dictionary
//! (`profiles/symbols/<firmware_train_id>/<module>.json`).
//!
//! Core schema types live in [`panadiga_profiles::types::forensic_maps`] and are re-exported
//! here without duplication; runtime query filters and safety gates live below.

pub use panadiga_profiles::{
    FirmwareSymbolIndex, FunctionSymbolEntry, SymbolAbiDetail, SymbolSideEffect,
};
use serde::{Deserialize, Serialize};

/// Curated annotation overlay (name, span, ABI, side-effect classification) merged atop static discovery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolAnnotationOverlay {
    pub va: String,
    #[serde(default)]
    pub size_bytes: Option<u32>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub abi: Option<String>,
    #[serde(default)]
    pub ret: Option<String>,
    #[serde(default)]
    pub side_effects: Option<SymbolSideEffect>,
    #[serde(default)]
    pub evidence_tier: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

/// Filter parameters for [`super::lookup_symbols`] and MCP `panadiga_symbol_lookup`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SymbolLookupQuery {
    pub train_id: Option<String>,
    pub module: Option<String>,
    pub va: Option<String>,
    pub name: Option<String>,
    pub caller_of: Option<String>,
    pub callee_of: Option<String>,
    pub side_effect: Option<SymbolSideEffect>,
    pub string_xref: Option<String>,
    pub mmio_xref: Option<String>,
    pub limit: Option<usize>,
}

/// Deterministic safety verdict emitted alongside lookup results.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolLookupSafetyGate {
    pub blocked_for_unattended_call: bool,
    pub destructive_matches: usize,
    pub warning: Option<String>,
}

/// Matched symbol annotated with its owning `(firmware_train_id, module, base_va)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolLookupMatch {
    pub firmware_train_id: String,
    pub module: String,
    pub base_va: String,
    pub symbol: FunctionSymbolEntry,
}

/// Structured response returned by [`super::lookup_symbols`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolLookupResponse {
    pub total_matches: usize,
    pub safety_gate: SymbolLookupSafetyGate,
    pub matches: Vec<SymbolLookupMatch>,
}
