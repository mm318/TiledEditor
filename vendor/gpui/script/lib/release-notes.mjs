import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

export const notesPath = "RELEASE_NOTES.md";
export const guidePath = "docs/src/reference/migrations.md";
const categories = new Map([
  ["breaking", "Breaking changes"],
  ["added", "Added"],
  ["changed", "Changed"],
  ["fixed", "Fixed"],
]);
const migrationUrl = "https://gpui.rs/docs/reference/migrations/#";
// Migrated entries retain their original attribution, not the conversion PR.
const attribution =
  / \(\[#(\d+)\]\(https:\/\/github\.com\/zed-industries\/gpui\/pull\/\1\)\)$/;

export function parseFragment(path, source) {
  const [, category, name, extra] = path.split("/");
  if (!categories.has(category))
    throw new Error(`${path}: unexpected release note category`);
  const slug = /^([a-z0-9]+(?:-[a-z0-9]+)*)\.md$/.exec(name)?.[1];
  if (!slug || extra) throw new Error(`${path}: expected kebab-case.md`);
  const [paragraph, ...rest] = source.trim().split(/\n[ \t]*\n/);
  const summary = paragraph.replace(/\s*\n\s*/g, " ");
  const crate = /^([a-z][a-z0-9_-]*(?:, [a-z][a-z0-9_-]*)*): \S/.exec(
    summary,
  )?.[1];
  if (!crate || /^ {0,3}(?:[-+*]|#{1,6})\s/m.test(paragraph))
    throw new Error(
      `${path}: expected one paragraph starting with "crate_name: Summary"`,
    );
  if (
    summary
      .replace(attribution, "")
      .includes("github.com/zed-industries/gpui/pull/")
  )
    throw new Error(
      `${path}: invalid PR attribution; omit the PR link for new entries`,
    );
  const linked = /\[.+\]\(#migration\)/.test(summary);
  const hasSection = rest.length > 0;
  if (linked !== hasSection || summary.includes(migrationUrl))
    throw new Error(
      `${path}: pair a [link](#migration) with a migration section`,
    );

  let migration;
  if (linked) {
    const heading = rest.shift();
    const body = rest.join("\n\n");
    if (
      !/^## \S[^\n]*$/.test(heading) ||
      heading.includes("{#") ||
      !body.trim()
    )
      throw new Error(
        `${path}: expected ## Title, a blank line and migration steps`,
      );
    migration = `#${heading} {#${slug}}\n\n${body}`;
  }
  return {
    path,
    category,
    crate,
    slug,
    migration,
    summary: summary.replaceAll("](#migration)", `](${migrationUrl}${slug})`),
  };
}

// Check the same headings before and after archiving a migration. Ignore
// Markdown examples, which can include headings with real migration IDs.
function checkHeadings(path, markdown, ids) {
  let fence;
  for (const [index, line] of markdown.split("\n").entries()) {
    const marker = /^ {0,3}(`{3,}|~{3,})/.exec(line)?.[1];
    if (fence) {
      if (marker?.startsWith(fence) && line.trim() === marker)
        fence = undefined;
      continue;
    }
    if (marker) {
      fence = marker;
      continue;
    }
    const heading = /^ {0,3}(#{1,6})(?:[ \t]|$)/.exec(line);
    if (!heading) continue;
    const pending = path !== guidePath;
    if (pending && index > 0 && heading[1].length <= 3)
      throw new Error(`${path}: only one migration section is allowed`);
    const id = /\s\{#([\w-]+)\}\s*$/.exec(line)?.[1];
    if (!id) continue;
    if (ids.has(id) || (pending && /^v\d+-\d+-\d+$/.test(id)))
      throw new Error(`${path}: duplicate or reserved migration ID ${id}`);
    ids.add(id);
  }
  if (fence) throw new Error(`${path}: unclosed code fence`);
}

export function readRelease(root) {
  const read = (path) =>
    readFileSync(join(root, path), "utf8").replaceAll("\r\n", "\n");
  const notes = read(notesPath);
  const guide = read(guidePath);
  const ids = new Set();
  checkHeadings(guidePath, guide, ids);
  const summaries = new Set();
  const fragments = [];
  const list = (path) => readdirSync(join(root, path), { withFileTypes: true });
  for (const dir of list("release_notes")) {
    if (dir.name === "README.md" && dir.isFile()) continue;
    const folder = `release_notes/${dir.name}`;
    if (!dir.isDirectory() || !categories.has(dir.name))
      throw new Error(`${folder}: unexpected release note category`);
    for (const file of list(folder)) {
      const path = `${folder}/${file.name}`;
      if (!file.isFile()) throw new Error(`${path}: expected kebab-case.md`);
      const fragment = parseFragment(path, read(path));
      const summary = fragment.summary.replace(attribution, "");
      if (summaries.has(summary)) throw new Error(`${path}: duplicate summary`);
      summaries.add(summary);
      if (fragment.migration) checkHeadings(path, fragment.migration, ids);
      fragments.push(fragment);
    }
  }
  return { notes, guide, fragments };
}

// Both preview and release insert the same Markdown at the same boundaries.
// The committed Unreleased sections must stay empty, even after a release.
function insert(source, heading, content) {
  const lines = source.split("\n");
  const start = lines.indexOf(heading);
  if (start < 0) throw new Error(`Missing ${heading}`);
  const history = lines
    .slice(start + 1)
    .join("\n")
    .trimStart();
  if (history && !history.startsWith("## "))
    throw new Error(
      `Put pending entries in release_notes/, not under ${heading}`,
    );
  if (!content) return source;
  return (
    [lines.slice(0, start + 1).join("\n"), content, history.trimEnd()]
      .filter(Boolean)
      .join("\n\n") + "\n"
  );
}

export function renderSections(fragments, release) {
  const sorted = fragments.toSorted(
    (a, b) =>
      a.crate.localeCompare(b.crate, "en") ||
      a.slug.localeCompare(b.slug, "en"),
  );
  const sections = [];
  const migrations = [];
  for (const [category, title] of categories) {
    const bullets = [];
    for (const fragment of sorted.filter((f) => f.category === category)) {
      let summary = fragment.summary;
      if (release && !attribution.test(summary)) {
        const pr = release.pullRequest(fragment.path);
        summary += ` ([#${pr}](https://github.com/zed-industries/gpui/pull/${pr}))`;
      }
      bullets.push(`- ${summary}`);
      if (fragment.migration) migrations.push(fragment.migration);
    }
    if (bullets.length) sections.push(`### ${title}\n\n${bullets.join("\n")}`);
  }
  if (release) {
    const title = `## ${release.version} — ${release.date}`;
    sections.unshift(title);
    if (migrations.length)
      migrations.unshift(
        `${title} {#v${release.version.replaceAll(".", "-")}}`,
      );
  }
  return { notes: sections.join("\n\n"), guide: migrations.join("\n\n") };
}

export function renderRelease({ notes, guide, fragments }, release) {
  const content = renderSections(fragments, release);
  return {
    notes: insert(notes, "## Unreleased", content.notes),
    guide: insert(guide, "## Unreleased {#unreleased}", content.guide),
  };
}
