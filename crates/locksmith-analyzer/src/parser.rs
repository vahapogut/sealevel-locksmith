//! Filesystem traversal and `syn` parsing for the analyzer.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use walkdir::{DirEntry, WalkDir};

/// Directories never worth descending into for source analysis.
const SKIP_DIRS: &[&str] = &[
    "target",
    "node_modules",
    ".git",
    ".next",
    "dist",
    "build",
    "coverage",
];

/// Recursively collect `.rs` files under `root`, skipping generated directories.
pub fn collect_rust_files(root: &Path) -> Vec<PathBuf> {
    WalkDir::new(root)
        .into_iter()
        .filter_entry(|e| !is_skipped_dir(e))
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "rs"))
        .collect()
}

fn is_skipped_dir(entry: &DirEntry) -> bool {
    entry.file_type().is_dir()
        && entry
            .file_name()
            .to_str()
            .is_some_and(|name| SKIP_DIRS.contains(&name))
}

/// Read and parse a single Rust source file into a `syn` AST.
pub fn parse_file(path: &Path) -> Result<syn::File> {
    let src = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read {}", path.display()))?;
    let ast =
        syn::parse_file(&src).with_context(|| format!("failed to parse {}", path.display()))?;
    Ok(ast)
}
