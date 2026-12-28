use gh_workflow::{
    Event, Expression, Job, PullRequest, PullRequestType, Step, Strategy, Use, Workflow,
    WorkflowCall, WorkflowCallSecret, WorkflowDispatch,
};
use indoc::indoc;
use serde_json::json;

use super::steps::{self, MACOS, UPLOAD_ARTIFACT, WINDOWS};

/// Without these the app is only signed for the computer that built it.
pub const MACOS_SIGNING_SECRETS: &[&str] = &[
    "MACOS_CERTIFICATE",
    "MACOS_CERTIFICATE_PASSWORD",
    "APPLE_NOTARIZATION_KEY",
    "APPLE_NOTARIZATION_KEY_ID",
    "APPLE_NOTARIZATION_ISSUER_ID",
];

/// Builds installers, which can be downloaded from the page of the run. Pull requests get them with
/// the label `run-bundling`, and releases through `release.yml`.
pub fn run_bundling() -> Workflow {
    let secrets = MACOS_SIGNING_SECRETS
        .iter()
        .map(|name| {
            let secret = WorkflowCallSecret::default().description("Signs the app for macOS");
            (name.to_string(), secret)
        })
        .collect::<indexmap::IndexMap<_, _>>();

    steps::workflow("Run bundling")
        .on(Event::default()
            .pull_request(
                PullRequest::default()
                    .add_type(PullRequestType::Labeled)
                    .add_type(PullRequestType::Synchronize),
            )
            .workflow_dispatch(WorkflowDispatch::default())
            .workflow_call(WorkflowCall::default().secrets(secrets)))
        .concurrency(steps::cancel_previous_runs(
            "${{ github.workflow }}-${{ github.ref }}-${{ github.event.label.name }}",
        ))
        .add_env(("CARGO_TERM_COLOR", "always"))
        .add_env(("CARGO_INCREMENTAL", "0"))
        .add_env(("RUST_BACKTRACE", "1"))
        .add_job("linux", linux())
        .add_job("macos", macos())
        .add_job("windows", windows())
}

fn linux() -> Job {
    bundle_job(
        "${{ matrix.os }}",
        // Bundles don't run on systems with an older glibc than the one they were built with, so
        // these are the oldest runners.
        json!({
            "include": [
                { "os": "ubuntu-22.04", "architecture": "x86_64" },
                { "os": "ubuntu-22.04-arm", "architecture": "aarch64" },
            ]
        }),
    )
    .add_step(steps::run("./script/bundle-linux"))
    .add_step(upload(
        "linux",
        indoc! {"
            target/release/codecraft-linux-${{ matrix.architecture }}.tar.gz
            target/codecraft-remote-server-linux-${{ matrix.architecture }}.gz
        "},
    ))
}

fn macos() -> Job {
    let job = bundle_job(MACOS, json!({ "architecture": ["aarch64", "x86_64"] }))
        .add_step(steps::setup_node())
        .add_step(
            steps::run(r#"./script/bundle-mac "$ARCHITECTURE-apple-darwin""#)
                .add_env(("ARCHITECTURE", "${{ matrix.architecture }}")),
        )
        .add_step(upload(
            "macos",
            indoc! {"
                target/${{ matrix.architecture }}-apple-darwin/release/CodeCraft-${{ matrix.architecture }}.dmg
                target/codecraft-remote-server-macos-${{ matrix.architecture }}.gz
            "},
        ));
    MACOS_SIGNING_SECRETS
        .iter()
        .fold(job, |job, name| job.add_env((*name, steps::secret(name))))
}

fn windows() -> Job {
    bundle_job(WINDOWS, json!({ "architecture": ["x86_64", "aarch64"] }))
        .add_step(
            steps::run("./script/bundle-windows.ps1 -Architecture $env:ARCHITECTURE")
                .add_env(("ARCHITECTURE", "${{ matrix.architecture }}")),
        )
        .add_step(upload(
            "windows",
            indoc! {"
                target/CodeCraft-${{ matrix.architecture }}.exe
                target/codecraft-remote-server-windows-${{ matrix.architecture }}.zip
            "},
        ))
}

/// A job for each entry of the matrix, which has an `architecture`.
fn bundle_job(runner: &str, matrix: serde_json::Value) -> Job {
    steps::job(runner)
        .cond(Expression::new(
            "github.event_name != 'pull_request' \
             || github.event.label.name == 'run-bundling' \
             || (github.event.action == 'synchronize' \
             && contains(github.event.pull_request.labels.*.name, 'run-bundling'))",
        ))
        .strategy(Strategy::default().fail_fast(false).matrix(matrix))
        .add_step(steps::setup_rust().with(steps::input([("use_ci_config", "false".into())])))
}

fn upload(platform: &str, paths: &str) -> Step<Use> {
    UPLOAD_ARTIFACT
        .step("Upload the installers")
        .with(steps::input([
            (
                "name",
                format!("codecraft-{platform}-${{{{ matrix.architecture }}}}").into(),
            ),
            ("path", paths.into()),
            ("if-no-files-found", "error".into()),
        ]))
}
