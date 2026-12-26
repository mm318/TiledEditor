import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const cli = fileURLToPath(new URL("../release-notes", import.meta.url));
const guide = "docs/src/reference/migrations.md";
const fragment = "release_notes/breaking/new-api.md";

function fixture(t) {
  const cwd = mkdtempSync(join(tmpdir(), "gpui-notes-"));
  t.after(() => rmSync(cwd, { recursive: true }));
  const write = (path, text) => writeFileSync(join(cwd, path), text);
  const read = (path) => readFileSync(join(cwd, path), "utf8");
  const run = (command, ...args) =>
    execFileSync(command, args, { cwd, encoding: "utf8", stdio: "pipe" });
  const notes = (...args) => run(process.execPath, cli, ...args);
  mkdirSync(join(cwd, "docs/src/reference"), { recursive: true });
  mkdirSync(join(cwd, "release_notes/breaking"), { recursive: true });
  write("RELEASE_NOTES.md", "# Notes\n\n## Unreleased\n");
  write(guide, "## Unreleased {#unreleased}\n\n## Older {#older}\n");
  run("git", "init", "-q");
  function commit(message) {
    run("git", "add", ".");
    run(
      "git",
      "-c",
      "user.name=Test",
      "-c",
      "user.email=test@example.org",
      "-c",
      "commit.gpgsign=false",
      "commit",
      "-qm",
      message,
    );
  }
  return { write, read, notes, commit, run, cwd };
}

test("range preview collects new fragments across a release, not checkout history", (t) => {
  const { write, notes, commit, run, cwd } = fixture(t);
  const old = "release_notes/breaking/old.md";
  write(old, "gpui: Existing change.");
  commit("Existing (#1)");
  const base = run("git", "rev-parse", "HEAD").trim();
  write(old, "gpui: Existing change clarified.");
  write(fragment, "gpui: Draft.");
  commit("Add API (#2)");
  write(fragment, "gpui: [Migrate](#migration).\n\n## Steps\n\nCall `new`.");
  commit("Clarify (#3)");
  notes("release", "0.4.0", "--date", "2027-01-15");
  commit("Release");
  write(fragment, "gpui: Next change.");
  const dropped = "release_notes/breaking/dropped.md";
  write(dropped, "gpui: Withdrawn.");
  commit("Next (#4)");
  rmSync(join(cwd, dropped));
  commit("Withdraw");
  const target = run("git", "rev-parse", "HEAD").trim();
  const preview = notes("preview", `${base}..HEAD`);
  assert.match(preview, /### Steps \{#new-api\}\n\nCall `new`/);
  assert.match(preview, /gpui: Next change/);
  assert.doesNotMatch(preview, /Existing|Draft|Older|Withdrawn|0\.4\.0/);
  write(fragment, "gpui: Later.");
  commit("Later (#5)");
  write(fragment, "Invalid working copy");
  assert.equal(notes("preview", `${base}..${target}`), preview);
  assert.doesNotMatch(notes("preview", "HEAD..HEAD"), /gpui:/);
  assert.throws(() => notes("preview", `HEAD..${base}`), /ancestor/);
  assert.throws(() => notes("preview", "HEAD...HEAD"), /OLD\.\.NEW/);
});

test("release refuses to omit tracked fragments in a sparse checkout", (t) => {
  const { write, read, notes, commit, run, cwd } = fixture(t);
  mkdirSync(join(cwd, "release_notes/fixed"));
  write(fragment, "gpui: Rename an API.");
  write("release_notes/fixed/layout.md", "gpui: Fix layout.");
  commit("Two changes (#42)");
  run("git", "sparse-checkout", "set", "--cone", "docs", "release_notes/fixed");
  assert.throws(() => read(fragment), { code: "ENOENT" });
  assert.throws(
    () => notes("release", "0.3.0", "--date", "2027-01-15"),
    /new-api.md/,
  );
  assert.equal(read("RELEASE_NOTES.md"), "# Notes\n\n## Unreleased\n");
  assert.equal(read("release_notes/fixed/layout.md"), "gpui: Fix layout.");
});

test("migration link text can contain indexing expressions", (t) => {
  const { write, notes } = fixture(t);
  write(
    fragment,
    "gpui: [Replace `items[i]`](#migration).\n\n## Steps\n\nUse `get`.",
  );
  assert.ok(
    notes("preview").includes(
      "[Replace `items[i]`](https://gpui.rs/docs/reference/migrations/#new-api)",
    ),
  );
});

test("migration examples keep their first line indented through release", (t) => {
  const { write, read, notes, commit } = fixture(t);
  const example = "    old();\n    new();";
  write(fragment, `gpui: [See](#migration).\n\n## Steps\n\n${example}`);
  commit("Example (#42)");
  assert.ok(notes("preview").includes(example));
  notes("release", "0.3.0", "--date", "2027-01-15");
  assert.ok(read(guide).includes(example));
});

test("migration subheadings cannot reuse a published anchor", (t) => {
  const { write, notes } = fixture(t);
  write(
    fragment,
    "gpui: [See](#migration).\n\n## Steps\n\n#### More {#older}\n\nUpdate.",
  );
  assert.throws(() => notes("check"), /new-api.md.*older/);
});

test("cut preserves links and attributes the introducing PR, not the edit", (t) => {
  const { write, read, notes, commit } = fixture(t);
  const entry = "gpui: [Migrate](#migration).\n\n## New API\n\nUse `new`.\n";
  write(fragment, entry);
  commit("Add API (#123)");
  write(fragment, entry.replace("Use", "Call"));
  commit("Clarify (#456)");
  const preview = notes("preview");
  assert.match(
    preview,
    /https:\/\/gpui.rs\/docs\/reference\/migrations\/#new-api/,
  );
  assert.match(preview, /### New API \{#new-api\}\n\nCall `new`/);
  notes("release", "0.3.0", "--date", "2027-01-15");
  assert.match(
    read("RELEASE_NOTES.md"),
    /## 0.3.0 — 2027-01-15\n\n### Breaking changes/,
  );
  assert.match(read("RELEASE_NOTES.md"), /#new-api\)\. \(\[#123\]/);
  assert.match(
    read(guide),
    /\{#v0-3-0\}\n\n### New API \{#new-api\}\n\nCall `new`\.\n\n## Older/,
  );
  assert.throws(() => read(fragment), { code: "ENOENT" });
  notes("check");
});

test("invalid migration pairs and reused anchors fail validation", (t) => {
  const { write, notes } = fixture(t);
  for (const entry of [
    "gpui: First.\n- gpui: Second.",
    "gpui: Wrong PR. ([#1](https://github.com/zed-industries/gpui/pull/2))",
    "gpui: [Missing](#migration).",
    "gpui: Unlinked.\n\n## Steps\n\nUpdate.",
    "gpui: [Empty](#migration).\n\n## Steps",
    "gpui: [Two](#migration).\n\n## A\n\nUpdate.\n\n## B\n\nAgain.",
  ]) {
    write(fragment, entry);
    assert.throws(() => notes("check"), /new-api.md/);
  }
  write(guide, "## Unreleased {#unreleased}\n\n## Older {#new-api}\n");
  write(fragment, "gpui: [See](#migration).\n\n## Steps\n\nUpdate.");
  assert.throws(() => notes("check"), /duplicate.*new-api/i);
});

test("unattributed cuts leave files intact; a simple change skips the guide", (t) => {
  const { write, read, notes, commit } = fixture(t);
  const before = read(guide);
  write(fragment, "gpui: Rename `old` to `new`.");
  commit("Missing attribution");
  const cut = () => notes("release", "0.3.0", "--date", "2027-01-15");
  assert.throws(cut, /new-api.md/);
  assert.equal(read("RELEASE_NOTES.md"), "# Notes\n\n## Unreleased\n");
  write(
    fragment,
    `${read(fragment)} ([#1](https://github.com/zed-industries/gpui/pull/1))`,
  );
  commit("Supply attribution");
  cut();
  assert.equal(read(guide), before);
  commit("Release");
  write(fragment, "gpui: Another change.");
  commit("Next (#2)");
  assert.throws(cut, /already released/);
});
