# Issue tracker: GitHub

Project issues and implementation specs live in GitHub Issues for `baldwinmatt/markview`. Use the `gh` CLI for GitHub operations. For Wayfinder and standalone grilling tickets, use the local workflow below.

## Conventions

- **Create an issue**: `gh issue create --title "..." --body "..."`. Use a heredoc for multi-line bodies.
- **Read an issue**: `gh issue view <number> --comments`, filtering comments by `jq` and also fetching labels.
- **List issues**: `gh issue list --state open --json number,title,body,labels,comments --jq '[.[] | {number, title, body, labels: [.labels[].name], comments: [.comments[].body]}]'` with appropriate `--label` and `--state` filters.
- **Comment on an issue**: `gh issue comment <number> --body "..."`
- **Apply / remove labels**: `gh issue edit <number> --add-label "..."` / `--remove-label "..."`
- **Close**: `gh issue close <number> --comment "..."`

Infer the repo from `git remote -v`; `gh` does this automatically when run inside a clone.

## Pull requests as a triage surface

**PRs as a request surface: no.** _(Set to `yes` if this repo treats external PRs as feature requests; `/triage` reads this flag.)_

When set to `yes`, PRs run through the same labels and states as issues, using the `gh pr` equivalents:

- **Read a PR**: `gh pr view <number> --comments` and `gh pr diff <number>` for the diff.
- **List external PRs for triage**: `gh pr list --state open --json number,title,body,labels,author,authorAssociation,comments` then keep only `authorAssociation` of `CONTRIBUTOR`, `FIRST_TIME_CONTRIBUTOR`, or `NONE` (drop `OWNER`/`MEMBER`/`COLLABORATOR`).
- **Comment / label / close**: `gh pr comment`, `gh pr edit --add-label`/`--remove-label`, `gh pr close`.

GitHub shares one number space across issues and PRs, so a bare `#42` may be either: resolve with `gh pr view 42` and fall back to `gh issue view 42`.

## When a skill says "publish to the issue tracker"

Create a GitHub issue.

## When a skill says "fetch the relevant ticket"

Run `gh issue view <number> --comments`.

## Wayfinding operations

Use the local Markdown tracker for Wayfinder. Each effort lives in the gitignored `.scratch/wayfinder/<map-slug>/` directory.

- **Map**. Write `map.md` with the Wayfinder map headings. Keep the order of tickets in their numbered filenames and link only resolved decisions from Decisions so far.
- **Tickets**. Write `tickets/<NN>-<ticket-slug>.md` with a title, type (`research`, `prototype`, `grilling`, or `task`), status (`open` or `closed`), assignee (blank when unclaimed), and a `Blocked by` field with relative links to prerequisite tickets. Put the question under `## Question`.
- **Frontier**. In filename order, choose the first open, unassigned ticket whose blockers are all closed. Re-read the ticket before claiming it and set its assignee before starting work.
- **Resolution**. Record the answer under `## Resolution`, close the ticket in its status field, and add a relative link and one-line gist to the map. Record out-of-scope decisions in the map’s Out of scope section.
- **GitHub references**. Link originating GitHub issues as context. When an existing GitHub map has a local copy, resume the local copy even if the invocation uses its original URL. Keep ongoing Wayfinder edits in the local tracker.

Save standalone grilling tickets under `.scratch/grilling/` using the same ticket format. Use a map’s ticket directory when the grilling belongs to that map.
