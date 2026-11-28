#![deny(unsafe_code)]

//! Queryable Ghidra Binary Maps (`profiles/forensic_atlas/ghidra_binary_maps.json`) and Forensic Atlas.

mod query;
#[cfg(test)]
mod tests;
mod types;

pub use query::{
    forensic_atlas_dir, forensic_atlas_path, ghidra_maps_path, load_forensic_atlas,
    load_ghidra_binary_maps, lookup_ghidra_map_program, query_ghidra_maps,
};
pub use types::{
    AtlasBitwisePattern, AtlasDocFunction, AtlasHeaderFooter, AtlasHexConstant,
    ForensicAtlasDocument, ForensicAtlasSummary, GhidraBinaryMapEntry, GhidraBinaryMapsBundle,
    GhidraMapQuery, GhidraMapQueryResponse,
};
