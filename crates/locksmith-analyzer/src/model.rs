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
///
/// `explicit_mut` is the literal `#[account(mut)]` token. `effective_writable` is
/// the declared transaction-metadata writability, which also includes
/// constraint-implied writes (init/realloc/close and referenced payer/close
/// destination roles). Footprint calculations use `effective_writable`; LOCK001
/// uses `explicit_mut`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountField {
    pub name: String,
    /// Normalized outer type name, e.g. `Account`, `Signer`, `Program`.
    pub type_name: String,
    /// Whether the field carries an explicit `#[account(mut)]` token.
    pub explicit_mut: bool,
    /// Whether the account is writable in the declared transaction metadata.
    pub effective_writable: bool,
    /// Deterministic, deduplicated reasons the account is `effective_writable`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub writable_reasons: Vec<String>,
    /// Whether the field carries an explicit `#[account(signer)]` constraint.
    pub explicit_signer_constraint: bool,
    /// Whether the account is a signer (`Signer` type or `#[account(signer)]`).
    pub effective_signer: bool,
    /// Reasons the account is `effective_signer` (`signer_type`/`signer_constraint`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub signer_reasons: Vec<String>,
    pub classification: Classification,
    /// Anchor constraints relevant to mutation (init/close/realloc/payer/...).
    #[serde(default, skip_serializing_if = "AccountConstraints::is_default")]
    pub constraints: AccountConstraints,
}

/// A minimal, normalized view of the Anchor `#[account(...)]` constraints that
/// can imply a mutation Anchor performs outside the visible handler body (during
/// account validation or exit processing).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountConstraints {
    #[serde(default, skip_serializing_if = "is_false")]
    pub init: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub init_if_needed: bool,
    /// `close = <field>`: the field that receives the closed account's lamports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub close_target: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub realloc: bool,
    /// `realloc::payer = <field>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub realloc_payer: Option<String>,
    /// `payer = <field>` (used with `init` / `init_if_needed`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payer: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub zero: bool,
    /// Whether a `seeds = [...]` constraint is present (i.e. a PDA).
    #[serde(default, skip_serializing_if = "is_false")]
    pub has_seeds: bool,
    /// Whether an `associated_token::...` constraint group is present.
    #[serde(default, skip_serializing_if = "is_false")]
    pub associated_token_init: bool,
}

impl AccountConstraints {
    /// True if no constraint is set (used to omit empty objects from JSON).
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// True if this account's own constraints imply Anchor may mutate it.
    pub fn implies_self_mutation(&self) -> bool {
        self.init || self.init_if_needed || self.close_target.is_some() || self.realloc || self.zero
    }
}

fn is_false(value: &bool) -> bool {
    !*value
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
