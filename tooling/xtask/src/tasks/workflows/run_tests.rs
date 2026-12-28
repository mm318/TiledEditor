use gh_workflow::{
    Event, Expression, Job, PullRequest, Push, Run, Step, Strategy, Use, Workflow, WorkflowDispatch,
};
use indoc::indoc;
use serde_json::json;

use super::steps::{
    self, INSTALL_TOOL, LINUX, LYCHEE, RUST_CACHE, SETUP_BUF, SETUP_MDBOOK, SETUP_PNPM, TYPOS,
    ZIZMOR,
};

/// The names that the default branch can have. Triggers can't refer to the default branch itself.
const DEFAULT_BRANCHES: [&str; 3] = ["main", "master", "codecraft"];

/// Pull requests and pushes are only checked on Linux, because macOS and Windows runners are slow and
/// use up more of the included minutes. Run the workflow by hand to check all platforms.
pub fn run_tests() -> Workflow {
    steps::workflow("Run tests")
        .on(Event::default()
            .pull_request(PullRequest::default())
            .push(Push::default().branches(DEFAULT_BRANCHES.map(String::from).to_vec()))
            .workflow_dispatch(WorkflowDispatch::default()))
        .concurrency(steps::cancel_previous_runs(
            "${{ github.workflow }}-${{ github.ref }}",
        ))
        .add_env(("CARGO_TERM_COLOR", "always"))
        .add_env(("CARGO_INCREMENTAL", "0"))
        // Debug information takes more space than the runners have.
        .add_env(("CARGO_PROFILE_DEV_DEBUG", "0"))
        .add_env(("RUST_BACKTRACE", "1"))
        .add_job("style", style())
        .add_job("scripts", scripts())
        .add_job("protobuf", protobuf())
        .add_job("dependencies", dependencies())
        .add_job("clippy", clippy())
        .add_job("tests", tests())
        .add_job("sandbox_tests_windows", sandbox_tests_windows())
        .add_job("doctests", doctests())
        .add_job("binaries", binaries())
        .add_job("remote_server", remote_server())
        .add_job("docs", docs())
}

fn style() -> Job {
    steps::job(LINUX)
        .add_step(
            Step::new("Check that a person reviewed the changes")
                .run(indoc! {r#"
                    if grep --quiet "confirm you've reviewed this PR" README.md; then
                      echo "Review the changes, and remove the note at the top of README.md."
                      exit 1
                    fi
                "#})
                .if_condition(Expression::new("github.event_name == 'pull_request'")),
        )
        .add_step(
            SETUP_PNPM
                .step("Set up pnpm")
                .with(steps::input([("version", "9".into())])),
        )
        .add_step(steps::run("./script/prettier"))
        .add_step(steps::run("cargo fmt --all -- --check"))
        .add_step(steps::run("./script/check-todos"))
        .add_step(steps::run("./script/check-keymaps"))
        .add_step(
            TYPOS
                .step("Check for typos")
                .with(steps::input([("config", "./.config/typos.toml".into())])),
        )
        .add_step(with_github_token(
            Step::new("Check the format of Tree-sitter queries").run(indoc! {r#"
                gh release download v3.15.1 --repo ribru17/ts_query_ls --pattern ts_query_ls-x86_64-unknown-linux-gnu.tar.gz --dir "$RUNNER_TEMP"
                tar -xf "$RUNNER_TEMP/ts_query_ls-x86_64-unknown-linux-gnu.tar.gz" -C "$RUNNER_TEMP"
                "$RUNNER_TEMP/ts_query_ls" format --check .
            "#}),
        ))
}

fn scripts() -> Job {
    steps::job(LINUX)
        .add_step(steps::run("./script/shellcheck-scripts error"))
        .add_step(
            Step::new("Check that the workflows are up to date").run(indoc! {r#"
                cargo xtask workflows
                if [[ -n "$(git status --porcelain .github)" ]]; then
                  git diff .github
                  echo "Run 'cargo xtask workflows', and commit the changes."
                  exit 1
                fi
            "#}),
        )
        .add_step(with_github_token(
            Step::new("Check workflows").run(indoc! {r#"
                gh release download v1.7.12 --repo rhysd/actionlint --pattern actionlint_1.7.12_linux_amd64.tar.gz --dir "$RUNNER_TEMP"
                tar -xf "$RUNNER_TEMP/actionlint_1.7.12_linux_amd64.tar.gz" -C "$RUNNER_TEMP" actionlint
                "$RUNNER_TEMP/actionlint" -color
            "#}),
        ))
        .add_step(
            ZIZMOR
                .step("Check the security of workflows")
                .with(steps::input([
                    ("advanced-security", false.into()),
                    ("min-severity", "high".into()),
                ])),
        )
}

fn protobuf() -> Job {
    steps::job(LINUX)
        .add_step(SETUP_BUF.step("Set up Buf").with(steps::input([
            ("version", "v1.29.0".into()),
            ("github_token", "${{ github.token }}".into()),
        ])))
        .add_step(steps::run("buf lint crates/proto/proto"))
        .add_step(steps::run(
            "buf format --diff --exit-code crates/proto/proto",
        ))
}

fn dependencies() -> Job {
    steps::job(LINUX)
        .add_step(
            INSTALL_TOOL
                .step("Install cargo-shear")
                .with(steps::input([("tool", "cargo-shear@1.14.1".into())])),
        )
        .add_step(
            Step::new("Check for unused dependencies")
                .run("cargo shear --locked --deny-warnings --check-test-targets"),
        )
        .add_step(Step::new("Check Cargo.lock").run("cargo update --locked --workspace"))
        .add_step(
            Step::new("Check dependencies between crates")
                .run("cargo test --package xtask -- workspace::"),
        )
        .add_step(steps::run("./script/check-licenses"))
        .add_step(steps::run("./script/generate-licenses"))
}

fn clippy() -> Job {
    platforms_job()
        .add_step(rust_cache())
        .add_step(
            steps::run("./script/clippy").if_condition(Expression::new("runner.os != 'Windows'")),
        )
        .add_step(
            steps::run("./script/clippy.ps1")
                .if_condition(Expression::new("runner.os == 'Windows'")),
        )
}

fn tests() -> Job {
    platforms_job()
        .add_step(rust_cache())
        .add_step(steps::setup_node())
        .add_step(
            INSTALL_TOOL
                .step("Install nextest")
                .with(steps::input([("tool", "nextest".into())])),
        )
        .add_step(
            // The sandbox of agents needs user namespaces.
            Step::new("Allow user namespaces")
                .run("sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0")
                .if_condition(Expression::new("runner.os == 'Linux'")),
        )
        .add_step(steps::run("cargo nextest run --workspace --no-fail-fast"))
}

fn sandbox_tests_windows() -> Job {
    // Other Windows images don't have the APIs that the sandbox uses.
    steps::rust_job("windows-11-arm")
        .cond(Expression::new("github.event_name == 'workflow_dispatch'"))
        .add_step(steps::run("cargo test --locked --package sandbox"))
}

fn doctests() -> Job {
    steps::rust_job(LINUX).add_step(steps::run("cargo test --workspace --doc --no-fail-fast"))
}

fn binaries() -> Job {
    steps::rust_job(LINUX).add_step(steps::run(
        "cargo build --workspace --bins --examples --features project_benchmarks/test-support",
    ))
}

/// The remote server is linked statically on Linux, which the other jobs don't cover.
fn remote_server() -> Job {
    steps::rust_job(LINUX)
        .add_env(("CC_x86_64_unknown_linux_musl", "musl-gcc"))
        .add_env((
            "CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS",
            "-C target-feature=+crt-static",
        ))
        .add_step(steps::run(
            "cargo check --locked --release --package remote_server --target x86_64-unknown-linux-musl",
        ))
}

fn docs() -> Job {
    steps::rust_job(LINUX)
        .add_step(steps::run("./script/generate-action-metadata"))
        .add_step(check_links("Check links in the sources", "./docs/src/**/*"))
        .add_step(
            SETUP_MDBOOK
                .step("Set up mdBook")
                .with(steps::input([("mdbook-version", "0.4.37".into())])),
        )
        .add_step(
            Step::new("Build the book")
                .run(indoc! {"
                    mkdir -p target/deploy
                    mdbook build ./docs --dest-dir=../target/deploy/docs/
                "})
                .add_env(("MDBOOK_BOOK__SITE_URL", "/docs/")),
        )
        .add_step(check_links("Check links in the book", "target/deploy/docs"))
}

/// A job for Linux, and for the other platforms too when the workflow is run by hand.
fn platforms_job() -> Job {
    let platforms = json!([LINUX, steps::MACOS, steps::WINDOWS]);
    let linux = json!([LINUX]);
    steps::rust_job("${{ matrix.os }}").strategy(Strategy::default().fail_fast(false).matrix(
        json!({
            "os": format!(
                "${{{{ fromJSON(github.event_name == 'workflow_dispatch' && '{platforms}' || '{linux}') }}}}"
            )
        }),
    ))
}

/// Pull requests can use the caches of the default branch, but not those of each other.
fn rust_cache() -> Step<Use> {
    RUST_CACHE.step("Cache dependencies").with(steps::input([(
        "save-if",
        "${{ github.event_name != 'pull_request' }}".into(),
    )]))
}

fn check_links(name: &str, files: &str) -> Step<Use> {
    let arguments =
        format!("--config .config/lychee.toml --no-progress --exclude '^http' '{files}'");
    LYCHEE.step(name).with(steps::input([
        ("args", arguments.into()),
        ("fail", true.into()),
        ("jobSummary", false.into()),
    ]))
}

fn with_github_token(step: Step<Run>) -> Step<Run> {
    step.add_env(("GH_TOKEN", "${{ github.token }}"))
}
