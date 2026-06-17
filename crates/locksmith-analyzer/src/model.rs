//! Report data model for Sealevel Locksmith.
//!
//! This is the **minimal** first-pass model. It can represent the Anchor
//! `#[derive(Accounts)]` structs discovered in a project together with their
//! fields. Later phases extend this with instruction-level summaries, warnings,
//! lock scores, and baseline/diff data (see `docs/architecture.md`).

use serde::{Deserialize, Serialize};

/// Schema version of the emitted report. Bumped when the JSON shape changes.
pub const SCHEMA_VERSION: &str = "0.1.0";

/// Top-level report produced by [`crate::analyze`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub schema_version: String,
    pub project: Project,
    pub accounts_structs: Vec<AccountsStruct>,
}

/// Information about the scanned project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    /// Path the user pointed the scanner at (normalized to forward slashes).
    pub path: String,
}

/// A Rust struct annotated with `#[derive(Accounts)]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountsStruct {
    pub name: String,
    pub fields: Vec<AccountField>,
}

/// A single field inside an `Accounts` struct.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountField {
    pub name: String,
    /// Outer type name, e.g. `Account`, `Signer`, `Program`, `UncheckedAccount`.
    pub type_name: String,
    /// Whether the field carries `#[account(mut)]` (writable).
    pub mutable: bool,
}
