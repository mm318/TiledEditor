mod tasks;
mod workspace;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "cargo xtask")]
struct Args {
    #[command(subcommand)]
    command: CliCommand,
}

#[derive(Subcommand)]
enum CliCommand {
    /// Runs `cargo clippy`.
    Clippy(tasks::clippy::ClippyArgs),
    Licenses(tasks::licenses::LicensesArgs),
    /// Checks that packages conform to a set of standards.
    PackageConformity(tasks::package_conformity::PackageConformityArgs),
    /// Runs the sandbox_linux NixOS VM tests.
    SandboxTests(tasks::sandbox_tests::SandboxTestsArgs),
    /// Generates the GitHub workflows in `.github/workflows`.
    Workflows(tasks::workflows::GenerateWorkflowArgs),
    /// Checks the GitHub workflows for script injection and excessive permissions.
    CheckWorkflows(tasks::workflow_checks::WorkflowValidationArgs),
}

fn main() -> Result<()> {
    let args = Args::parse();

    match args.command {
        CliCommand::Clippy(args) => tasks::clippy::run_clippy(args),
        CliCommand::Licenses(args) => tasks::licenses::run_licenses(args),
        CliCommand::PackageConformity(args) => {
            tasks::package_conformity::run_package_conformity(args)
        }
        CliCommand::SandboxTests(args) => tasks::sandbox_tests::run_sandbox_tests(args),
        CliCommand::Workflows(args) => tasks::workflows::run_workflows(args),
        CliCommand::CheckWorkflows(args) => tasks::workflow_checks::validate(args),
    }
}
