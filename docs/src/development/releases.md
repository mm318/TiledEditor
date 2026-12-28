---
title: Making a Release - CodeCraft
description: "How to publish a version of CodeCraft on the releases page of its GitHub repository."
---

# Making a Release

`script/release` tags the last commit of your branch with a version, and pushes the tag to GitHub. That starts the workflow in `.github/workflows/release.yml`, which builds CodeCraft for Linux, macOS and Windows, and attaches the files to a draft release. Nobody else sees the draft until you publish it.

The script only pushes the tag. It stops when there's something to commit or to push first, so a release with a new version takes two runs:

1. Run the script with the new version:

   ```sh
   script/release 1.37.0
   ```

   It sets the version in `crates/codecraft/Cargo.toml` and `Cargo.lock`, and stops because these changes aren't committed.

2. Commit and push them:

   ```sh
   git commit --message "Release 1.37.0" Cargo.lock crates/codecraft/Cargo.toml
   git push
   ```

3. Run the script again. It creates the tag `v1.37.0` and pushes it to the remote that your branch is pushed to.
4. Once the workflow is done, open the draft on the releases page of the repository. Edit the notes, which list the changes since the previous release, and publish it.

If the version is already set and pushed, the first run pushes the tag.

On the `preview` channel, which is set in `crates/codecraft/RELEASE_CHANNEL`, tags end with `-pre`, and the releases are marked as pre-releases.

Don't use `git push --tags`. It also pushes the tags of Zed, whose commits have their own workflows. Zed's tags have the same names as those of CodeCraft. If the script finds such a tag in your clone, it tells you how to delete it.

If one of the builds fails, there's no draft. Run the failed jobs again from the page of the workflow, or fix the problem and release a new version.

To build the files without making a release, run the "Run bundling" workflow from the Actions page. They're at the bottom of the page of the run. GitHub only offers this for workflows that are on the default branch of the repository.

## Signing

The files aren't signed. macOS blocks such apps after a download, until you choose **Open Anyway** in the "Privacy & Security" section of the System Settings. Windows shows a warning when you run the installer.

Signing for macOS needs a membership in the Apple Developer Program. Set `IDENTITY` and `APPLE_NOTARIZATION_TEAM` in `script/bundle-mac` to your own team, replace the provisioning profiles in `crates/codecraft/contents` with yours, and add the secrets that `.github/workflows/run_bundling.yml` lists to the repository.
