use gh_workflow::{
    Concurrency, Input, Job, Level, Permissions, Run, Step, StepValue, Use, Workflow,
};
use serde_json::Value;

pub const LINUX: &str = "ubuntu-24.04";
pub const MACOS: &str = "macos-latest";
pub const WINDOWS: &str = "windows-2022";

/// An action, pinned to a commit so that nobody can change what a tag refers to.
///
/// Renovate finds these through a regular expression in `.github/renovate.json`.
pub struct Action {
    repository: &'static str,
    digest: &'static str,
    version: &'static str,
}

impl Action {
    const fn new(repository: &'static str, digest: &'static str, version: &'static str) -> Self {
        Self {
            repository,
            digest,
            version,
        }
    }

    pub fn step(&self, name: &str) -> Step<Use> {
        uses(
            name,
            format!("{}@{} # {}", self.repository, self.digest, self.version),
        )
    }
}

pub const CHECKOUT: Action = Action::new(
    "actions/checkout",
    "93cb6efe18208431cddfb8368fd83d5badbf9bfd",
    "v5.0.1",
);
pub const DOWNLOAD_ARTIFACT: Action = Action::new(
    "actions/download-artifact",
    "9000827ccba6bdab643e8b6fd33ac0654aef8333",
    "v8.0.2",
);
pub const INSTALL_NIX: Action = Action::new(
    "cachix/install-nix-action",
    "02a151ada4993995686f9ed4f1be7cfbb229e56f",
    "v31",
);
pub const INSTALL_TOOL: Action = Action::new(
    "taiki-e/install-action",
    "a6b2e2dcd845ddd7f509ce4f3ed3d922b80cc5d9",
    "v2.84.0",
);
pub const LYCHEE: Action = Action::new(
    "lycheeverse/lychee-action",
    "82202e5e9c2f4ef1a55a3d02563e1cb6041e5332",
    "v2.4.1",
);
pub const RUST_CACHE: Action = Action::new(
    "Swatinem/rust-cache",
    "d1527c8f67ef9af357290475d4af4b0fab8f12e0",
    "v2.9.3",
);
pub const SETUP_BUF: Action = Action::new(
    "bufbuild/buf-setup-action",
    "a47c93e0b1648d5651a065437926377d060baa99",
    "v1.50.0",
);
pub const SETUP_MDBOOK: Action = Action::new(
    "peaceiris/actions-mdbook",
    "ee69d230fe19748b7abf22df32acaa93833fad08",
    "v2.0.0",
);
pub const SETUP_NODE: Action = Action::new(
    "actions/setup-node",
    "48b55a011bda9f5d6aeb4c2d9c7362e8dae4041e",
    "v6.4.0",
);
pub const SETUP_PNPM: Action = Action::new(
    "pnpm/action-setup",
    "fc06bc1257f339d1d5d8b3a19a8cae5388b55320",
    "v4.4.0",
);
pub const TYPOS: Action = Action::new(
    "crate-ci/typos",
    "2d0ce569feab1f8752f1dde43cc2f2aa53236e06",
    "v1.40.0",
);
pub const UPLOAD_ARTIFACT: Action = Action::new(
    "actions/upload-artifact",
    "043fb46d1a93c77aae656e7c1c64a875d1fc6a0a",
    "v7.0.1",
);
pub const ZIZMOR: Action = Action::new(
    "zizmorcore/zizmor-action",
    "6599ee8b7a49aef6a770f63d261d214911a7ce02",
    "v0.6.0",
);

/// Turns the versions of actions into comments. The serializer can't write comments, so it quotes the
/// whole value instead.
pub fn uncover_action_versions(workflow: &str) -> String {
    workflow
        .lines()
        .map(|line| {
            if line.contains("uses: '") {
                line.replace('\'', "")
            } else {
                line.to_string()
            }
        })
        .map(|line| line + "\n")
        .collect()
}

pub fn secret(name: &str) -> String {
    format!("${{{{ secrets.{name} }}}}")
}

/// A workflow whose jobs can only read the repository, unless they ask for more.
pub fn workflow(name: &str) -> Workflow {
    Workflow::new(name).permissions(Permissions::default().contents(Level::Read))
}

pub fn cancel_previous_runs(group: &str) -> Concurrency {
    Concurrency::new(gh_workflow::Expression::new(group)).cancel_in_progress(true)
}

/// A job that starts by checking out the repository.
pub fn job(runner: &str) -> Job {
    Job::default()
        .runs_on(runner)
        .add_step(CHECKOUT.step("Check out the repository"))
}

/// A job like [`job`], whose steps can build the workspace.
pub fn rust_job(runner: &str) -> Job {
    job(runner).add_step(setup_rust())
}

pub fn setup_rust() -> Step<Use> {
    uses("Set up Rust", "./.github/actions/setup_rust".to_string())
}

pub fn setup_node() -> Step<Use> {
    SETUP_NODE.step("Set up Node.js").with(input([
        ("node-version", "24".into()),
        ("package-manager-cache", false.into()),
    ]))
}

/// A step that's named after its command.
pub fn run(command: &str) -> Step<Run> {
    Step {
        value: StepValue::run(command),
        marker: Run,
    }
}

pub fn input<const COUNT: usize>(values: [(&str, Value); COUNT]) -> Input {
    values
        .into_iter()
        .fold(Input::default(), |input, (key, value)| {
            input.add(key, value)
        })
}

fn uses(name: &str, action: String) -> Step<Use> {
    Step {
        value: StepValue {
            name: Some(name.to_string()),
            uses: Some(action),
            ..Default::default()
        },
        marker: Use,
    }
}
