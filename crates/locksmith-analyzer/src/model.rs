//! Report data model for Sealevel Locksmith.
//!
//! This model represents the Anchor `#[derive(Accounts)]` structs discovered in
//! a project, the instruction-level account footprint derived by mapping those
//! structs to their handlers, a deterministic `lock_score`, and the warnings
//! produced by the rule engine. Everything is **heuristic** and source-level.
//!
//! `lock_score` is an account-lock footprint signal, **not** a security score or
//! a performance guarantee.

use serde::{Deserialize, Serialize};

/// Schema version of the emitted report. Bumped when the JSON shape changes.
pub const SCHEMA_VERSION: &str = "0.1.0";

/// Top-level report produced by [`crate::analyze`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub schema_version: String,
    pub project: Project,
    pub summary: Summary,
    pub instructions: Vec<Instruction>,
    /// All discovered `Accounts` structs (including those not mapped to a
    /// handler), kept for transparency.
    pub accounts_structs: Vec<AccountsStruct>,
    /// All warnings, aggregated across instructions plus project-level rules.
    pub warnings: Vec<Warning>,
}

/// Information about the scanned project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    /// Path the user pointed the scanner at (normalized to forward slashes).
    pub path: String,
}

/// Project-wide aggregate counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    pub instructions_total: usize,
    pub accounts_total: usize,
    pub writable_accounts_total: usize,
    pub high_lock_instructions: usize,
    pub warnings_total: usize,
}

/// An instruction: a handler mapped to its `Accounts` struct, with footprint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Instruction {
    pub name: String,
    pub accounts_struct: String,
    pub accounts_total: usize,
    pub writable_accounts: usize,
    pub readonly_accounts: usize,
    pub signers: usize,
    pub program_accounts: usize,
    pub sysvar_accounts: usize,
    pub unchecked_accounts: usize,
    pub remaining_accounts_usage: bool,
    pub lock_score: u32,
    pub label: Label,
    pub accounts: Vec<AccountField>,
    pub warnings: Vec<Warning>,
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
    /// Normalized outer type name, e.g. `Account`, `Signer`, `Program`.
    pub type_name: String,
    /// Whether the field carries `#[account(mut)]` (writable).
    pub mutable: bool,
    /// Whether the field is a signer (currently inferred from the type).
    pub signer: bool,
    pub classification: Classification,
}

/// Coarse classification of an account field's role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Classification {
    DataAccount,
    AccountLoader,
    Signer,
    Program,
    Interface,
    Sysvar,
    Unchecked,
    SystemAccount,
    Mint,
    TokenAccount,
    Unknown,
}

/// Lock-footprint label derived from `lock_score`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Label {
    Low,
    Medium,
    High,
}

/// A single rule warning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Warning {
    pub rule: String,
    pub severity: Severity,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instruction: Option<String>,
}

/// Warning severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Low,
    Medium,
    High,
}
