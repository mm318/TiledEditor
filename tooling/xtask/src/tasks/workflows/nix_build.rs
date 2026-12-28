use gh_workflow::{Event, Job, Strategy, Workflow, WorkflowDispatch};
use serde_json::json;

use super::steps::{self, INSTALL_NIX, LINUX, MACOS};

pub fn nix_build() -> Workflow {
    steps::workflow("Nix build")
        .on(Event::default().workflow_dispatch(WorkflowDispatch::default()))
        .add_job("build", build())
}

fn build() -> Job {
    steps::job("${{ matrix.os }}")
        .strategy(
            Strategy::default()
                .fail_fast(false)
                .matrix(json!({ "os": [LINUX, MACOS] })),
        )
        .add_step(INSTALL_NIX.step("Install Nix").with(steps::input([(
            "github_access_token",
            "${{ github.token }}".into(),
        )])))
        .add_step(steps::run("nix build .#default -L --accept-flake-config"))
}
