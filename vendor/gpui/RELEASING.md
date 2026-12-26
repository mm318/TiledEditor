# Releasing GPUI

Prepare the notes in **[GPUI](https://github.com/zed-industries/gpui)**.
Publish the crates from **[Zed → Actions → publish_gpui](https://github.com/zed-industries/zed/actions/workflows/publish_gpui.yml)**.
Merging a GPUI PR deploys the notes, not the crates. The publishing workflow
creates tags, not a GitHub release.

## 1. Choose a version and coordinate the cut

Check [gpui on crates.io](https://crates.io/crates/gpui/versions) and the
latest `publish_gpui` run. If a release is incomplete, [recover it](#recovering-a-failed-release)
before starting another. Agree on a new `X.Y.Z` version and release date.
Use the same explicit version throughout, without a `v` prefix.

You need a complete GPUI checkout with full Git history, Node.js 22.23.4 or
newer, and permission to run Zed Actions and create GPUI releases. The commands
below use an authenticated GitHub CLI. Run them from the GPUI repository root.

Coordinate with maintainers to keep GPUI `main` steady from the release PR
through the publish plan. **Each dispatch reads GPUI `main` afresh.** The
branch selector in Actions selects Zed's workflow, not the GPUI source.
There is no GPUI SHA input or approval pause after planning.

## 2. Prepare the release PR

Start a branch from current GPUI `main` with a clean working tree. Set
`VERSION` and `RELEASE_DATE` to the agreed values (examples below).
Check that each `#[deprecated]` added since the last release has `since` set
to `VERSION`. Keep the original `since` values for older deprecations.

```sh
VERSION=0.4.0
RELEASE_DATE=2027-01-15
./script/release-notes check
./script/release-notes preview
```

Compare the preview with the changes since the previous release. CI validates
fragments but cannot tell if a PR omitted one. Commit any corrections before
assembling the notes.

```sh
./script/release-notes release "$VERSION" --date "$RELEASE_DATE"
git diff --stat
git diff -- RELEASE_NOTES.md docs/src/reference/migrations.md
./script/release-notes check
```

Review the version, date, PR attribution and migration links. Include the
generated files and **all consumed fragment deletions** in the PR. See
[Cutting a release](release_notes/README.md#cutting-a-release) for attribution
errors. Don't enable publishing or edit Cargo versions on `main`; the
publisher prepares release-only manifests.

Wait for CI and review, merge the PR, and record its full merged commit SHA.
Check that this is still the tip of GPUI `main`:

```sh
gh api repos/zed-industries/gpui/commits/main --jq .sha
```

## 3. Review a dry run

```sh
gh workflow run publish_gpui.yml --repo zed-industries/zed --ref main \
  -f version="$VERSION" -f dry_run=true
```

In [Actions](https://github.com/zed-industries/zed/actions/workflows/publish_gpui.yml),
open your run and download the `gpui-release` artifact. Review `release.json`:

- `version` matches the notes and the `zed-industries/gpui` repository's
  `revision` matches the merged SHA.
- The other repositories and revisions match the dependency forks you expect.
- Check the published crate names and `first_publish` entries. The plan log
  shows the dependency-first order and registry status.

Stop on surprises. A dry run only generates the plan. It does not prepare,
package or publish crates. The optional `bump` input (`major`, `minor` or
`patch`, default `minor`) lets the planner choose a version from registry
state; `version` overrides it.

## 4. Publish

Recheck GPUI `main` against the reviewed SHA. If it moved, review the new
commits, reconcile the notes and repeat the dry run. **`dry_run` defaults to
false.** The following dispatch makes live changes, including registry
configuration during planning:

```sh
gh workflow run publish_gpui.yml --repo zed-industries/zed --ref main \
  -f version="$VERSION" -f dry_run=false
```

Record the run URL. Check the live plan against the dry run as soon as it
appears. The [workflow](https://github.com/zed-industries/zed/blob/main/.github/workflows/publish_gpui.yml)
proceeds automatically:

1. `plan` checks ownership and trusted publishing, updates registry settings
   as needed and generates a new `release.json`.
2. `prepare` generates a manifest patch per repository in parallel.
3. `publish` runs one crate at a time, dependencies first. For each repository
   the bot updates its dedicated `GPUI` branch, commits the prepared manifests
   and lockfile, and tags the commit (`vX.Y.Z` for GPUI, `gpui-vX.Y.Z` for
   forks). It publishes from the tag. Quota waits are normal.
4. `update_owners` invites missing owners for first-time publications.

Zed Actions supplies the Zippy GitHub App credentials and `GPUI_CRATES_IO_TOKEN`
for registry administration and first publishes. Existing crates use crates.io
trusted publishing via OIDC. No local publishing token is needed.

## 5. Verify and announce

- Check every planned crate and version on crates.io, not just `gpui`. Verify
  owner invitations for new crates. A tag alone does not prove publication.
- Check the [GPUI tag](https://github.com/zed-industries/gpui/tags). Its release
  commit's **parent** should be the GPUI revision from the live plan.
- Check the [website deployment](https://github.com/zed-industries/gpui/actions/workflows/deploy_docs.yml).
  If auto-deploy is off, run it on GPUI `main` with `target: production`
  (see [website publishing](website/README.md#publishing)). Follow the links
  from the [release notes](https://gpui.rs/docs/reference/release-notes/) to
  the [migration guide](https://gpui.rs/docs/reference/migrations/).
- [Draft a GPUI GitHub release](https://github.com/zed-industries/gpui/releases/new)
  using the **existing** `vX.Y.Z` tag. Copy only this version's section from
  [RELEASE_NOTES.md](RELEASE_NOTES.md), preview the links and publish.

## Recovering a failed release

Keep the original run URL and `release.json`. Check the failed job, existing
tags and crates.io before retrying. Cancelling a run does not undo writes.

- **Transient failure after planning:** Prefer **Re-run failed jobs** on the
  original Zed run to reuse the successful plan. The publisher reuses existing
  tags and skips crate versions already on crates.io. Verify the whole plan
  afterwards, including jobs skipped or cancelled by the failure.
- **New dispatch required:** Use the original explicit version and dry-run
  again. Compare every revision with the original plan. If a tag points to
  a different source revision, stop. Don't move tags or mix different source
  revisions under one version. Coordinate a corrective release with the
  maintainers if published code needs changing; crates.io versions cannot
  be overwritten.
- **Only owner invitations, the website or the announcement failed:** Fix
  that step separately. Don't republish the crates.
