//! `locksmith` — account-lock hygiene & writable-footprint analyzer for
//! Solana/Anchor programs.
//!
//! Local and read-only: no RPC, no wallet, no private keys, no signing.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};

use locksmith_analyzer::analyze;
use locksmith_analyzer::model::Report;
use locksmith_report::json::to_json_string;

#[derive(Parser)]
#[command(
    name = "locksmith",
    version,
    about = "Account-lock hygiene & writable-footprint analyzer for Solana/Anchor"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Scan an Anchor program directory and report its Accounts structs.
    Scan {
        /// Path to the Anchor program directory.
        path: PathBuf,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        output: OutputFormat,
    },
    /// Create a baseline JSON file (planned for a later phase).
    Baseline {
        /// Path to the Anchor program directory.
        path: PathBuf,
    },
    /// Compare against a baseline (planned for a later phase).
    Check {
        /// Path to the Anchor program directory.
        path: PathBuf,
    },
    /// Explain a rule by id, e.g. LOCK001 (planned for a later phase).
    Explain {
        /// Rule identifier.
        rule: String,
    },
}

#[derive(Copy, Clone, ValueEnum)]
enum OutputFormat {
    Text,
    Json,
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<ExitCode> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Scan { path, output } => {
            let report = analyze(&path)?;
            match output {
                OutputFormat::Json => println!("{}", to_json_string(&report)?),
                OutputFormat::Text => print_text(&report),
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Baseline { .. } | Commands::Check { .. } | Commands::Explain { .. } => {
            eprintln!("this subcommand is not implemented yet in the v0.1 first pass");
            Ok(ExitCode::FAILURE)
        }
    }
}

fn print_text(report: &Report) {
    println!("Sealevel Locksmith — scan of {}", report.project.path);
    println!("Instructions: {}", report.summary.instructions_total);
    println!(
        "Writable accounts: {} | Warnings: {}",
        report.summary.writable_accounts_total, report.summary.warnings_total
    );

    for ix in &report.instructions {
        let label = format!("{:?}", ix.label).to_lowercase();
        println!();
        println!(
            "  {} [struct {}]  writable={} score={} ({})",
            ix.name, ix.accounts_struct, ix.writable_accounts, ix.lock_score, label
        );
        for w in &ix.warnings {
            let sev = format!("{:?}", w.severity).to_lowercase();
            println!("    - {} ({sev}): {}", w.rule, w.message);
        }
    }

    // Project-level warnings without an instruction context (e.g. LOCK010).
    let orphan_warnings: Vec<_> = report
        .warnings
        .iter()
        .filter(|w| w.instruction.is_none())
        .collect();
    if !orphan_warnings.is_empty() {
        println!();
        println!("  Project-level warnings:");
        for w in orphan_warnings {
            let sev = format!("{:?}", w.severity).to_lowercase();
            println!("    - {} ({sev}): {}", w.rule, w.message);
        }
    }

    println!();
    println!("Note: lock_score is an account-lock footprint signal, not a security score.");
}
