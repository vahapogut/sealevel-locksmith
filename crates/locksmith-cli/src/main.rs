//! `locksmith` — declared writable-account footprint analyzer for Solana Anchor
//! programs.
//!
//! Local and read-only: no RPC, no wallet, no private keys, no signing. This is
//! a static hygiene tool, not a security scanner.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand, ValueEnum};

use locksmith_analyzer::analyze;
use locksmith_analyzer::baseline::{self, Baseline};
use locksmith_analyzer::diff::{self, DiffOutcome};
use locksmith_analyzer::model::Report;
use locksmith_analyzer::rules::{self, RuleDoc, RuleStatus};
use locksmith_report::json::to_json_string;
use locksmith_report::markdown::to_markdown;

#[derive(Parser)]
#[command(
    name = "locksmith",
    version,
    about = "Declared writable-account footprint analyzer for Solana Anchor programs",
    long_about = "Sealevel Locksmith statically analyzes Anchor program source for its declared \
                  writable-account footprint and account-lock hygiene. Local and read-only; not a \
                  security scanner."
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Analyze a local Anchor program source directory.
    Scan {
        /// Path to the Anchor program source directory.
        path: PathBuf,
        /// Output format.
        #[arg(long, value_enum, default_value_t = OutputFormat::Text)]
        output: OutputFormat,
        /// Write the rendered report to a file instead of stdout.
        #[arg(long)]
        save: Option<PathBuf>,
    },
    /// Save the current declared writable-account footprint as a baseline.
    Baseline {
        /// Path to the Anchor program source directory.
        path: PathBuf,
        /// Output baseline file.
        #[arg(long)]
        out: PathBuf,
    },
    /// Compare the current footprint against a saved baseline (LOCK008).
    Check {
        /// Path to the Anchor program source directory.
        path: PathBuf,
        /// Baseline file to compare against.
        #[arg(long)]
        baseline: PathBuf,
        /// Exit non-zero when a medium/high regression is detected.
        #[arg(long)]
        fail_on_regression: bool,
    },
    /// Explain a Locksmith rule (e.g. LOCK001).
    Explain {
        /// Rule code (e.g. LOCK002).
        rule: String,
    },
}

#[derive(Copy, Clone, ValueEnum)]
enum OutputFormat {
    Text,
    Json,
    Markdown,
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
        Commands::Scan { path, output, save } => {
            validate_project_dir(&path)?;
            let report = analyze(&path)?;
            let rendered = match output {
                OutputFormat::Json => to_json_string(&report)?,
                OutputFormat::Markdown => to_markdown(&report),
                OutputFormat::Text => render_text(&report),
            };
            if let Some(file) = save {
                std::fs::write(&file, &rendered)
                    .with_context(|| format!("failed to write {}", file.display()))?;
                println!("Saved report to {}", file.display());
            } else {
                println!("{rendered}");
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Baseline { path, out } => {
            validate_project_dir(&path)?;
            let report = analyze(&path)?;
            let baseline = Baseline::from_report(&report, baseline::now_iso8601());
            baseline::save(&baseline, &out)?;
            println!(
                "Saved baseline for {} instruction(s) to {}",
                baseline.instructions.len(),
                out.display()
            );
            Ok(ExitCode::SUCCESS)
        }
        Commands::Check {
            path,
            baseline: baseline_path,
            fail_on_regression,
        } => {
            validate_project_dir(&path)?;
            let baseline = baseline::load(&baseline_path)?;
            let report = analyze(&path)?;
            let outcome = diff::diff(&baseline, &report);
            print_diff(&outcome);

            let failing = diff::has_failing_regression(&outcome.regressions);
            if fail_on_regression && failing {
                Ok(ExitCode::FAILURE)
            } else {
                Ok(ExitCode::SUCCESS)
            }
        }
        Commands::Explain { rule } => match rules::explain(&rule) {
            Some(doc) => {
                print_rule_doc(&doc);
                Ok(ExitCode::SUCCESS)
            }
            None => {
                eprintln!(
                    "error: unknown rule '{}'. Known rules: {}.",
                    rule,
                    rules::all_rule_codes().join(", ")
                );
                Ok(ExitCode::FAILURE)
            }
        },
    }
}

/// Validate that the scan target exists and is a directory, with a clear error.
fn validate_project_dir(path: &Path) -> Result<()> {
    if !path.exists() {
        bail!("project path does not exist: {}", path.display());
    }
    if !path.is_dir() {
        bail!(
            "expected a directory but found a file: {} (point Locksmith at the program source directory)",
            path.display()
        );
    }
    Ok(())
}

fn render_text(report: &Report) -> String {
    use std::fmt::Write;
    let mut out = String::new();

    let _ = writeln!(out, "Sealevel Locksmith — scan of {}", report.project.path);
    let _ = writeln!(out, "Instructions: {}", report.summary.instructions_total);
    let _ = writeln!(
        out,
        "Writable accounts: {} | Warnings: {}",
        report.summary.writable_accounts_total, report.summary.warnings_total
    );

    for ix in &report.instructions {
        let _ = writeln!(out);
        let _ = writeln!(
            out,
            "  {} [struct {}]  writable={} score={} ({})",
            ix.name,
            ix.accounts_struct,
            ix.writable_accounts,
            ix.lock_score,
            format!("{:?}", ix.label).to_lowercase()
        );
        for w in &ix.warnings {
            let _ = writeln!(
                out,
                "    - {} ({}): {}",
                w.rule,
                format!("{:?}", w.severity).to_lowercase(),
                w.message
            );
        }
    }

    let orphans: Vec<_> = report
        .warnings
        .iter()
        .filter(|w| w.instruction.is_none())
        .collect();
    if !orphans.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "  Project-level warnings:");
        for w in orphans {
            let _ = writeln!(
                out,
                "    - {} ({}): {}",
                w.rule,
                format!("{:?}", w.severity).to_lowercase(),
                w.message
            );
        }
    }

    let _ = writeln!(out);
    let _ = write!(
        out,
        "Note: lock_score is an account-lock footprint signal, not a security score."
    );
    out
}

fn print_diff(outcome: &DiffOutcome) {
    if outcome.regressions.is_empty() {
        println!("No account-footprint regressions detected.");
    } else {
        println!("Account-footprint changes ({}):", outcome.regressions.len());
        for w in &outcome.regressions {
            println!(
                "  - {} ({}): {}",
                w.rule,
                format!("{:?}", w.severity).to_lowercase(),
                w.message
            );
        }
    }
    for removed in &outcome.removed {
        println!("  (info) Instruction '{removed}' was removed since the baseline.");
    }
}

fn print_rule_doc(doc: &RuleDoc) {
    let status = match doc.status {
        RuleStatus::Implemented => "implemented",
        RuleStatus::Planned => "planned",
    };
    println!("{} — {}", doc.code, doc.name);
    println!("Status: {status}");
    println!("Heuristic: {}", if doc.heuristic { "yes" } else { "no" });
    println!();
    println!("What it means:");
    println!("  {}", doc.meaning);
    println!();
    println!("Severity:");
    println!("  {}", doc.severity_behavior);
    println!();
    println!("Why it matters for Solana:");
    println!("  {}", doc.why_solana);
}
