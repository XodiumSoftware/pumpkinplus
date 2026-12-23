# GraphQL reference: pumpkinplus issues

Run these with `gh api graphql -f query='...'`. Add `--jq` to extract values. The token needs the `project` scope for field, type, and project operations.

## Look up issue fields and options

`IssueFields` is a union, so query the common fields through concrete type fragments:

```bash
gh api graphql -f query='{
  repository(owner: "XodiumSoftware", name: "pumpkinplus") {
    issueFields(first: 50) {
      nodes {
        __typename
        ... on IssueFieldSingleSelect { id name options { id name } }
        ... on IssueFieldMultiSelect { id name options { id name } }
        ... on IssueFieldText { id name }
        ... on IssueFieldNumber { id name }
        ... on IssueFieldDate { id name }
      }
    }
  }
}' --jq '.data.repository.issueFields.nodes'
```

Selecting `id`, `name`, or `options` directly on `nodes` fails with `selectionMismatch`.

## Look up issue types

```bash
gh api graphql -f query='{
  repository(owner: "XodiumSoftware", name: "pumpkinplus") {
    issueTypes(first: 20) { nodes { id name } }
  }
}' --jq '.data.repository.issueTypes.nodes'
```

## Values known on 2026-12-23

Re-query if a mutation rejects an ID; opaque IDs change if a field or type is recreated.

Priority field `IFSS_kgDOAZdaZg`:

| Option | ID |
| --- | --- |
| P0 | `IFSSO_kgDOAsjGvg` |
| P1 | `IFSSO_kgDOAsjGvw` |
| P2 | `IFSSO_kgDOAsjGwA` |
| P3 | `IFSSO_kgDOAsjGwQ` |

Effort field `IFSS_kgDOAZdaaQ`:

| Option | ID |
| --- | --- |
| Dark Souls | `IFSSO_kgDOBN_nMg` |
| Extreme | `IFSSO_kgDOBN_nMw` |
| Hard | `IFSSO_kgDOAsjGwg` |
| Medium | `IFSSO_kgDOAsjGww` |
| Easy | `IFSSO_kgDOAsjGxA` |

Issue types:

| Type | ID |
| --- | --- |
| Task | `IT_kwDOCMxBZ84BOsxp` |
| Bug | `IT_kwDOCMxBZ84BOsxt` |
| Feature | `IT_kwDOCMxBZ84BOsxv` |
| Deps | `IT_kwDOCMxBZ84BwFm0` |

Projects:

| Project | ID |
| --- | --- |
| Xodium Planning Board #4 | `PVT_kwDOCMxBZ84AgQ26` |
| [TEMPLATE] Xodium Planning Board #8 | `PVT_kwDOCMxBZ84AnezY` (do not use) |

## Look up an issue node ID

```bash
gh api graphql -f query='{
  repository(owner: "XodiumSoftware", name: "pumpkinplus") {
    issue(number: 123) { id number }
  }
}' --jq '.data.repository.issue'
```

Several issues at once, using aliases:

```bash
gh api graphql -f query='{
  repository(owner: "XodiumSoftware", name: "pumpkinplus") {
    i123: issue(number: 123) { id }
    i124: issue(number: 124) { id }
  }
}' --jq '.data.repository | to_entries[] | "\(.key) \(.value.id)"'
```

## Set Priority and Effort

One mutation can set both fields on one issue:

```bash
gh api graphql -f query='mutation {
  setIssueFieldValue(input: {
    issueId: "<ISSUE_ID>",
    issueFields: [
      { fieldId: "IFSS_kgDOAZdaZg", singleSelectOptionId: "<PRIORITY_OPTION_ID>" },
      { fieldId: "IFSS_kgDOAZdaaQ", singleSelectOptionId: "<EFFORT_OPTION_ID>" }
    ]
  }) { issue { number } }
}'
```

## Set issue type

Only needed when the type was not passed to `gh issue create --type`:

```bash
gh api graphql -f query='mutation {
  updateIssue(input: { id: "<ISSUE_ID>", issueTypeId: "<TYPE_ID>" }) {
    issue { number issueType { name } }
  }
}'
```

## Look up the project

```bash
gh api graphql -f query='{
  organization(login: "XodiumSoftware") {
    projectsV2(first: 50) { nodes { id number title } }
  }
}' --jq '.data.organization.projectsV2.nodes'
```

Match the title exactly. The template project is a separate entry.

## Add an issue to the board

```bash
gh api graphql -f query='mutation {
  addProjectV2ItemById(input: {
    projectId: "PVT_kwDOCMxBZ84AgQ26",
    contentId: "<ISSUE_ID>"
  }) { item { id } }
}'
```

## Check project membership before adding

```bash
gh api graphql -f query='{
  repository(owner: "XodiumSoftware", name: "pumpkinplus") {
    issue(number: 123) {
      projectItems(first: 10) { nodes { project { number title } } }
    }
  }
}' --jq '.data.repository.issue.projectItems.nodes'
```

## Verify metadata in one query

```bash
gh api graphql -f query='{
  repository(owner: "XodiumSoftware", name: "pumpkinplus") {
    issues(first: 50, states: OPEN) {
      nodes {
        number
        issueType { name }
        assignees(first: 5) { nodes { login } }
        projectItems(first: 10) { nodes { project { number } } }
        issueFieldValues(first: 10) {
          nodes {
            ... on IssueFieldSingleSelectValue {
              name
              field { ... on IssueFieldSingleSelect { name } }
            }
          }
        }
      }
    }
  }
}'
```

`IssueFieldSingleSelectValue` exposes the selected option as `name`, not `option`. Verify additions through `issue.projectItems`; the project's `items` connection may lag.

## Batch mutations

Independent mutations can share one request, with one alias per issue:

```bash
gh api graphql -f query='mutation {
  a123: updateIssue(input: { id: "<ISSUE_ID_123>", issueTypeId: "IT_kwDOCMxBZ84BOsxp" }) { issue { number } }
  a124: updateIssue(input: { id: "<ISSUE_ID_124>", issueTypeId: "IT_kwDOCMxBZ84BOsxp" }) { issue { number } }
}'
```

If one operation in the batch fails, inspect the per-alias errors instead of assuming the whole batch is unusable.
