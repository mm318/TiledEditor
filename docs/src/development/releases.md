---
title: Making a Release - CodeCraft
description: "How to publish a version of CodeCraft on the releases page of its GitHub repository."
---

# Making a Release

Pushing a version tag to GitHub starts the workflow in `.github/workflows/release.yml`. It builds CodeCraft for Linux, macOS and Windows, and attaches the files to a draft release. Nobody else sees the draft until you publish it.

1. Set the new `version` in `crates/codecraft/Cargo.toml`, and run `cargo check -p codecraft` to update `Cargo.lock`.
2. Commit both files.
3. Tag the commit with `v` and the version, and push the branch and the tag to your repository. Replace `<remote>` and `<branch>` with yours:

   ```sh
   git tag v1.36.0
   git push <remote> <branch> v1.36.0
   ```

   Don't use `git push --tags`. It also pushes the tags of Zed, whose commits have their own workflows.

4. Once the workflow is done, open the draft on the releases page of the repository. Edit the notes, which list the changes since the previous release, and publish it.

The workflow stops early if the tag doesn't match the version. On the `preview` channel, which is set in `crates/codecraft/RELEASE_CHANNEL`, tags end with `-pre`, and the releases are marked as pre-releases.

If one of the builds fails, there's no draft. Run the failed jobs again from the page of the workflow, or fix the problem and make a new version.

To build the files without making a release, run the "Run bundling" workflow from the Actions page. They're at the bottom of the page of the run.

## Signing

The files aren't signed. macOS blocks such apps after a download, until you choose **Open Anyway** in the "Privacy & Security" section of the System Settings. Windows shows a warning when you run the installer.

Signing for macOS needs a membership in the Apple Developer Program. Set `IDENTITY` and `APPLE_NOTARIZATION_TEAM` in `script/bundle-mac` to your own team, replace the provisioning profiles in `crates/codecraft/contents` with yours, and add the secrets that `.github/workflows/run_bundling.yml` lists to the repository.
