---
name: add-issue
description: Create GitHub issues for pumpkinplus with the repository's content conventions, built-in Type/Priority/Effort fields, Xodium Planning Board linkage, and self-assignment. Use when asked to file, create, or track a task, bug, improvement, or plan item as an issue.
---

# Add a GitHub Issue

Use this skill whenever work needs to be recorded as an issue in `XodiumSoftware/pumpkinplus`. It covers content conventions, the built-in metadata fields, board linkage, and verification.

## Access

- Always pass `--repo XodiumSoftware/pumpkinplus` to `gh`.
- Verify authentication with `gh auth status`.
- Issue fields, issue types, and project operations need the `project` scope. Check with:
  `gh api -i user | grep -i x-oauth-scopes`
  If `project` is missing, ask the user to run `gh auth refresh -s project -h github.com` and approve it in the browser. Do not try to complete the device flow silently.
- In Git Bash on Windows, omit the leading slash in `gh api` endpoints (`gh api repos/...`, not `/repos/...`), or the path is rewritten as a filesystem path.

## Content conventions

- One independent task per issue.
- Title: imperative, sentence case, no trailing period, no conventional-commit prefix.
  Example: `Cache merged ASCII wordmark glyphs instead of rebuilding them every frame`.
- Body structure:
  - A short context paragraph: what is wrong or missing today, with file paths in backticks.
  - `## Proposal` with concrete steps.
  - `## Acceptance criteria` as `- [ ]` checkboxes.
  - `## Verification` with the exact commands or manual checks.
- Ground every claim in the current tree. Do not describe behavior from memory.
- Do **not** put Priority, Effort, or Type in the body. They are built-in fields, not prose.
- Query the repository's labels with `gh label list --repo XodiumSoftware/pumpkinplus --limit 50`.
  Prefer `Bug`, `Enhancement`, `Feature`, `Refactor`, `Documentation`, `CI`, or
  `Dependencies` when they exist. Project-specific labels such as `rust` or
  `github_actions` take precedence when they describe the work better. If no label fits,
  omit `--label` and mention it; ask before creating a new label.
- Draft the body in `.issues-tmp/<slug>.md`, create with `--body-file`, and delete `.issues-tmp` at the end. Never commit these files.

## Built-in fields

The repository uses GitHub issue types and custom issue fields:

| Field | Values |
| --- | --- |
| Type | `Task`, `Bug`, `Feature`, `Deps` |
| Priority | `P0`, `P1`, `P2`, `P3` |
| Effort | `Easy`, `Medium`, `Hard`, `Extreme`, `Dark Souls` |

`gh issue create --type <name>` sets the type. Priority and Effort require GraphQL; resolve field and option IDs at creation time instead of trusting stored IDs. See `references/graphql.md` for lookup queries, known IDs, and mutation templates.

Assign the person filing the issue with `--assignee @me`.

## Project board

Link every issue to the org project titled exactly `Xodium Planning Board` (number 4). Never use `[TEMPLATE] Xodium Planning Board` (number 8).

Check `issue.projectItems` before adding so a retry cannot create a duplicate item. After `addProjectV2ItemById`, verify membership through the issue; the project's `items` connection can lag and briefly omit new items.

## Workflow

1. Check auth and the `project` scope.
2. Write the body to `.issues-tmp/<slug>.md`.
3. Create the issue:

   ```bash
   gh issue create \
     --repo XodiumSoftware/pumpkinplus \
     --title "<imperative title>" \
     --body-file .issues-tmp/<slug>.md \
     --label "<label>" \
     --type Task \
     --assignee @me
   ```

4. Fetch the issue's node ID.
5. Set Priority and Effort with one `setIssueFieldValue` mutation.
6. Add the issue to Xodium Planning Board #4.
7. Verify type, assignee, fields, and project membership in one query.
8. Delete `.issues-tmp` and report the issue URL with its metadata.

For several issues, batch independent GraphQL mutations with aliases in one request, one alias per issue number. Create the issues first, then apply metadata.

## Pitfalls

- Missing `project` scope fails with `INSUFFICIENT_SCOPES`; refresh the token before retrying.
- `setIssueFieldValue` takes the issue node ID plus a list of `issueFields`; single-select fields use `singleSelectOptionId`. One mutation can set Priority and Effort together.
- `updateIssue` takes the issue node ID and `issueTypeId`; use it only when the type was not set at creation.
- Field, option, type, and project IDs are opaque. Re-query them if a mutation rejects an ID.
- The issue body is not metadata. Keep priorities and estimates out of it.
