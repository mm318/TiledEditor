use gh_workflow::{Event, Job, Level, Permissions, Push, Step, UsesJob, Workflow};

use super::{
    run_bundling::MACOS_SIGNING_SECRETS,
    steps::{self, CHECKOUT, DOWNLOAD_ARTIFACT},
};

/// Builds installers for a version tag, and attaches them to a draft release. See
/// `docs/src/development/releases.md`.
pub fn release() -> Workflow {
    steps::workflow("Release")
        .on(Event::default().push(Push::default().tags(vec!["v*".to_string()])))
        .add_job("check_tag", check_tag())
        .add_job("bundle", bundle())
        .add_job("draft_release", draft_release())
}

fn check_tag() -> Job {
    script_job().add_step(
        Step::new("Check that the tag matches the version")
            .run("./script/determine-release-channel")
            // Reading the version doesn't need the toolchain that builds the app.
            .add_env(("RUSTUP_TOOLCHAIN", "stable")),
    )
}

fn bundle() -> Job<UsesJob> {
    let secrets = MACOS_SIGNING_SECRETS
        .iter()
        .map(|name| (name.to_string(), steps::secret(name)))
        .collect::<indexmap::IndexMap<_, _>>();
    Job::default()
        .add_need("check_tag")
        .uses_local(".github/workflows/run_bundling.yml")
        .secrets(secrets)
}

fn draft_release() -> Job {
    script_job()
        .add_need("bundle")
        .permissions(Permissions::default().contents(Level::Write))
        .add_step(
            DOWNLOAD_ARTIFACT
                .step("Download the installers")
                .with(steps::input([("path", "release-assets".into())])),
        )
        .add_step(
            Step::new("Create the draft release")
                .run("./script/create-draft-release release-assets")
                .add_env(("GH_TOKEN", "${{ github.token }}"))
                .add_env(("GH_REPO", "${{ github.repository }}")),
        )
}

/// A job that doesn't leave the token where the scripts of the repository can read it.
fn script_job() -> Job {
    Job::default().runs_on("ubuntu-latest").add_step(
        CHECKOUT
            .step("Check out the repository")
            .with(steps::input([("persist-credentials", false.into())])),
    )
}
