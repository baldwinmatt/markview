# markview

`markview` is a small Markdown viewer written in idiomatic Rust. It keeps Markdown parsing and frontend rendering separate, so the same core can target a terminal, a native macOS WebKit window, or another renderer later.

## Install locally

```sh
cargo install --path .
```

To build the macOS GUI binary:

```sh
cargo build --features gui --bin markview-gui
```

To create a local macOS app bundle around the Cargo-built GUI binary:

```sh
sh packaging/macos/bundle.sh
open target/macos/Markview.app
```

To create a local release zip:

```sh
make package-macos
```

## Usage

### Terminal and HTML

```sh
markview README.md
cat README.md | markview --no-color
markview --width 72 notes.md
markview --html README.md > README.html
```

| Option | Effect |
| --- | --- |
| `--html` | Print a complete HTML document instead of terminal output. |
| `-w`, `--width <COLUMNS>` | Wrap terminal text at `COLUMNS` (minimum 20, default 88). |
| `--no-color` | Drop ANSI colors, keep bold text attributes. |

### Local server

```sh
markview --serve notes.md                    # http://localhost:7878
markview --serve notes.md api.md             # explicit doc set with navigation
markview --serve docs/                       # top-level Markdown files in docs/
markview --serve --recurse docs/             # docs/ and every Markdown file below it
markview --serve notes.md --port 8080        # specific port
markview --serve docs/ --port 0              # any free port, printed on start
markview --serve --open --daemon docs/       # background server, browser opened
```

| Option | Effect |
| --- | --- |
| `--serve` | Serve the given files, or a directory's Markdown files, over HTTP with navigation between documents. |
| `--port <PORT>` | Listen on `PORT` (default 7878). `--port 0` picks any free port and prints it, which suits scripts and agents running several servers. Port values use ASCII decimal digits without a sign or leading zeros. The old `--serve 8080 notes.md` positional form is rejected. |
| `--recurse` | Discover Markdown files at any depth. Takes a single directory; hidden and symlinked directories are skipped. |
| `--annotate` | Enable adding and changing review comments in the browser. With `MARKVIEW_API_TOKEN` set, agents can also write through the [Agent HTTP API](#agent-http-api). |
| `--open` | Open the default browser once the server is ready. |
| `--daemon` | Run in the background and return after the child is ready, printing the PID and URL. Logs go to `.markview-serve-<PORT>.log` in the current directory. |

`--port` and `--recurse` also work with `--review`. `--open`, `--daemon`, and `--annotate` require `--serve`.

Served pages use a top bar, a document navigation column on the left and, with review enabled, a Comments / Outline column on the right. The top bar's Light / Auto / Dark toggle overrides the system theme and is remembered in the browser; Auto follows the system.

On a phone, in either orientation, a bar at the bottom opens the document list, outline, comments and (with `--review`) the verdict as sheets over the page.

The server renders Markdown as HTML and live-reloads open browser tabs whenever a served file changes (a file watcher feeds a `/events` server-sent-events stream). It serves the listed documents and assets allowlisted by relative Markdown image/link destinations (`![]()` and `[]()`, including reference-style links). Referenced assets inside hidden directories are allowed, except anything under a `.markview` directory: the whole tree is blocked, so annotation stores and their lock files are never served as assets. Raw HTML `<img src>` and absolute destinations do not add assets; those files return 404 unless independently allowlisted. `/favicon.ico` has a separate local-file/built-in fallback. Other files return 404. It binds to `127.0.0.1`; to view it from another machine, forward the port over SSH first, e.g. `ssh -L 8080:localhost:8080 user@host`.

For directory collections, `/` chooses the top-level `README.md`, then `index.md` (case-insensitive), then the first relative Markdown path sorted by byte order. Explicit file sets use their first FILE argument. A one-document directory has an empty navigation area. Hidden files/directories and symlinked directories are excluded from document discovery, while aliases of already discovered files are silently dropped. Explicit file sets reject duplicate/aliased inputs.

On daemon startup failure, read the log path printed by the launcher with `cat`, report that underlying error, and remove the failed log. Daemon children retain their concrete `--port` in process arguments; foreground processes may omit it or show `0`, so read their startup banner for the actual port. Unix daemons inherit the bound listener, keeping the selected port reserved throughout startup.

### Mermaid diagrams

A fenced `mermaid` block renders as a diagram in `--serve` and `--review`. The
renderer is bundled, so it works offline. The source shows until the diagram is
ready, and stays in place with a short error if the diagram is invalid.

In review pages, **Comment on diagram** comments on the whole fence and
**Show source** lets you select specific text. `markview --third-party-notices`
prints the bundled licenses.

### Request a collection verdict

```sh
markview --review notes.md api.md
markview --review --recurse --gate docs/
markview --review --no-open --port 8080 notes.md
```

`--review` opens an annotatable browser session and waits in the foreground.
The URL goes to stderr. The reviewer can **Approve** or **Request changes**
for the entire served collection. Request changes requires at least one
saved open comment. Approval can include open comments.

Once the reviewer confirms, stdout contains the verdict and saved open
comments from that collection, including comments saved before the session.
Both verdicts exit 0. With `--gate`, Request changes exits 2.
Ctrl+C cancels a pending review. Use `--annotations` to recover saved
comments if a session ends without a verdict.

The default port is ephemeral. For SSH, use `--no-open` with a fixed
`--port` and forward the same port on both sides, for example
`ssh -L 8080:localhost:8080 user@host`.

### Reviewer identity and permissions

By default everyone who can write is anonymous and equal. Behind a proxy that
signs people in and names them in a request header, such as
[Tunnel](https://github.com/baldwinmatt/Tunnel)'s `X-Tunnel-User`, markview can
tell reviewers apart:

```sh
markview --review --port 7878 --trust-user-header X-Tunnel-User \
  --owner you@example.com --default-role commenter docs/
tunnel 7878 --rewrite-host
```

| Option | Effect |
| --- | --- |
| `--trust-user-header <NAME>` | Take the reviewer's email from this request header. Requires `--annotate` or `--review`. |
| `--owner <EMAIL>` | The reviewer with this email is the owner. |
| `--default-role <ROLE>` | What other reviewers get: `viewer` (default) or `commenter`. |
| `--commenter <EMAIL>` | Let this reviewer comment. Repeatable. |
| `--approver <EMAIL>` | Let this reviewer comment and give the verdict. Repeatable. An email named twice gets the higher role. |

Roles are read at startup; restart the server to change them.

**Only trust a header your proxy overwrites.** markview never signs anyone in,
so a proxy that passes a visitor's own header through lets them claim to be
anyone.

| Role | May |
| --- | --- |
| Viewer | Read documents and comments. |
| Commenter | Also add comments, and edit, delete, resolve or reopen their own. |
| Approver | Also resolve or reopen any comment, and give the verdict. |
| Owner | Also delete any comment. |

Nobody can edit another author's words in the browser. A comment with no
recorded author counts as the owner's. A role never allows more than the mode
does.

At startup markview prints an owner link. It works once and makes that browser
the owner on `localhost`. A request with neither the header nor the owner
cookie is read-only.

Each new comment records `author`, the part of the email before `@`, and
`author_id`, a hash of the whole email keyed with
`~/.config/markview/identity.key` (or under `$XDG_CONFIG_HOME`). The email is
never written to the comment file. The verdict names who gave it.

With identity on, the agent API writes as `agent`: it may add comments,
resolve any comment, and edit, delete or reopen only its own. It cannot give
the verdict.

### Review comments

```sh
markview --serve --annotate --open notes.md
markview --annotations notes.md docs/
markview --annotations --include-resolved notes.md
```

| Option | Effect |
| --- | --- |
| `--annotate` | With `--serve`, enable adding and changing review comments in the browser. Without it, existing comments are shown read-only. |
| `--annotations` | List open comments for the given Markdown files or directories as Markdown, with current line numbers. It is a mode of its own and cannot be combined with `--serve`, `--html` or `--width`. |
| `--include-resolved` | With `--annotations`, also list resolved comments, after the open ones. |

Select rendered text and click **Comment** or press Ctrl/Cmd+Shift+K, or
choose **Comment on document**. A selection can hold at most 1,000 characters.
Use Cmd/Ctrl+Enter to save the comment and Escape to cancel it; Escape asks
first if the draft has text. Choose **Edit**, **Resolve**, **Reopen**, or **Delete**
on a card; **Delete** asks for confirmation in the card. Existing comments are
available for read-only review with `--serve` alone. In macOS Preview, comments
share the table-of-contents sidebar, which opens when you start a comment. Use
**View → Add Comment** (Cmd+Shift+K) on a selection. Save a dirty or untitled
tab before adding a comment.
**Copy open comments as Markdown** puts the document's saved open comments on
the clipboard in the `--annotations` format, for pasting into an agent or chat.
It also works on read-only `--serve` pages and leaves the comments untouched.
New comments have four quick labels. **Question**, **Needs a test**,
**Out of scope**, and **Nit** save a blank draft immediately or prefix
a draft that already has text.

Single-key shortcuts are on by default in the browser and macOS Preview.
Use the **Single-key shortcuts** toggle in the annotations panel to turn
them off. The browser remembers the choice for its current origin. The
macOS app saves it in its preferences.
Hover over the **?** next to the toggle or activate it to see the shortcuts,
even when they are off.

| Key | Action |
| --- | --- |
| `j` / `k` | Focus the next or previous visible annotation, wrapping at the ends. |
| `c` | Comment on the selection or, with no selection, on the document. |
| `e` | Edit the focused comment. |
| `r` | Resolve or reopen the focused comment. |
| `Escape` | Cancel the composer or clear the focused annotation. |

The browser and GUI update when the shared Markdown store changes. A comment
whose text is missing or ambiguous stays visible as **Detached** with its
last-known lines. It reattaches when Markview finds a unique match again.

Markview canonicalizes the document path and picks the nearest ancestor
with a `.markview/annotations/` directory. Otherwise it uses the nearest
ancestor with a `.git` entry, or the document's own directory outside Git.
Paths mirror the source tree below that root. For example, repository file
`docs/notes.md` maps to `.markview/annotations/docs/notes.md`. Commit
`.markview/` to share the Markdown comments, or add `.markview/` to
`.gitignore` for local review. Exclude the generated `*.markview-lock` files
if you commit comments. Store files are created with ordinary permissions
(your umask applies) and keep their mode when Markview rewrites them.

`/_markview/` is a reserved route prefix, like `/events`. A directory named
`_markview` at the top of a served directory is not served; Markview prints a
warning naming it at startup. The annotation endpoint under that prefix
answers only when the page is opened as `localhost:<port>` or
`127.0.0.1:<port>`. Opened through any other host name, the page is read-only
and says where to open it instead.

Agents can run `markview --annotations <FILE or DIR>...` to see open comments
and current lines: text comments in document order, then whole-document
comments, then detached ones. Each document's output names its store file,
relative to the working directory when the store is below it. A document that
cannot be listed is reported on stderr as `error: <document>: <problem>`; the
others are still listed and the command exits non-zero. After addressing a
comment, change its header from `[open]` to `[resolved]` in the store. A
section header must stay exactly `## a<N> [open|resolved] <anchor>`: a
different case, an extra space or a trailing space turns it into comment text,
which the listing warns about. Markview locks its own writes and
compares the on-disk file immediately before committing. A direct edit can
still race between that comparison and the final rename or removal. Re-read
the store immediately before editing it and verify the intended change after
saving.

### Alerts and code copy

Start a blockquote with `[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]`, or
`[!CAUTION]` to render a GitHub alert. The terminal shows a bold title, and
HTML uses a titled border that stays visible in print.

In the browser and macOS Preview, hover over a code block or Tab to its
**Copy** button to copy the displayed code, including indentation and the
trailing newline. On touch devices, the button is always visible.

### Diff blocks

Use a fenced code block with a case-insensitive label: `diff`, `patch`, or
`udiff`. Diff row colours are always on in the GUI,
`--html` output, and `--serve` pages, and follow the light or dark theme.
The terminal renderer shows diff code without row colouring. Only Rust keyword
highlighting requires the `highlight` Cargo feature.

Added lines (`+`) are green, removed lines (`-`) are red, and hunk headers
(`@@`) are blue. File and git preamble headers use neutral, bold text, including
mode changes and rename/copy metadata. After a hunk header, comment lines such
as `--- removed comment` are deletions, while ordinary context stays uncoloured.
Format-patch separators and signatures also stay uncoloured.

````markdown
```diff
--- a/example.txt
+++ b/example.txt
@@ -1 +1 @@
-old text
+new text
```
````

### macOS GUI

```sh
cargo run --features gui --bin markview-gui -- README.md docs/notes.md
```

With no files, the GUI opens piped stdin as an untitled tab, or restores the previous session's tabs.

The GUI renders Markdown through the system WebKit view and includes:

- Toolbar actions for Open, Edit/Preview, Save, Refresh, Print, sidebar visibility, auto-refresh, theme selection, recent files, and find-in-document.
- A per-tab Markdown editor: toggle a tab into a plain-text editor (Cmd+E), edit the raw source, and toggle back to a live preview. Unsaved tabs show a dirty indicator; Cmd+S (or File > Save) writes the active tab back to its file, prompting for a destination if the tab has none yet.
- Right-click a tab and choose Edit to open that document's editor, or Copy Path to copy its full canonical file path (the resolved target for a symlink). Copy Path is disabled for untitled documents.
- The editor highlights Markdown syntax, shows spelling squiggles on macOS for prose and link labels, excluding code, link destinations, bare URLs, autolinks, reference definitions, and HTML markup/blocks, and offers a collapsible Markdown syntax reference beside the source. The editor soft-wraps within the available window space and has no separate resize handle. Standard Cut, Copy, Paste, Undo, and Redo shortcuts are available.
- Tabs for multiple open documents, including per-tab close buttons and overflow scrolling.
- Relative links to Markdown files open in a new tab, resolved beside the linking document. Links from unsaved untitled documents show an error instead.
- External `http` and `https` links ask for confirmation (Cancel or Open in Browser) before opening in the default browser.
- Markdown document registration for bundled `.app` builds.
- A sidebar with the table of contents and review comments for file-backed Preview tabs.
- Auto-refresh for file-backed tabs when files change on disk, with a modified indicator when auto-refresh is disabled or a tab has unsaved edits.
- Scroll preservation when switching tabs or refreshing content.
- Drag-and-drop opening for `.md`, `.markdown`, and `.mdown` files.
- Local preferences for theme, sidebar visibility, auto-refresh, window size, recent files, and restoring the last open files.

Preferences are stored locally in `~/Library/Application Support/markview/preferences.conf` on macOS.

Run `markview --help` or `markview-gui --help` for the same option summary in the terminal.

## Design

- Pluggable frontends: `FrontendRenderer` separates document input from terminal and HTML output.
- Shared rendered model: `RenderedDocument` exposes HTML body content and heading navigation data for alternate frontend engines.
- Proper GUI rendering: the GUI path renders Markdown to HTML/CSS and displays it in the system WebKit WebView on macOS, with toolbar actions and tabs handled through a small Rust/WebView bridge.
- Portable core: parsing and rendering live in the library; GUI dependencies are optional behind the `gui` feature.
- Fast enough for local viewing: the terminal renderer is single-pass, and the GUI uses the OS web engine instead of embedding a browser runtime.
- Local app bundle: `packaging/macos/bundle.sh` wraps the Cargo-built GUI binary in `target/macos/Markview.app` with app metadata, a small icon, and Markdown document registration.
- Local packaging: `make package-macos` creates `target/dist/markview-<version>-macos.zip` from a release app bundle.
- CI-ready: GitHub Actions runs formatting, clippy, and CLI/core tests. The macOS GUI is not built in CI; run `make test` on a Mac after changing it.
- Release-ready: pushing a `v*` tag packages the macOS app and publishes a GitHub release with the zip attached.
- Tested: terminal rendering, HTML rendering, app tab/refresh state, CLI behavior, and frontend substitution are covered by unit and integration tests.

See the [architecture guide](docs/architecture.md) for the core types, GUI flow, persistence, packaging, and release process. The [roadmap](docs/roadmap.md) tracks project plans, and [architecture decision records](docs/adrs/) explain the design choices.

## Development workflow

`make test` runs both Rust test configurations, `node --test tests/editor.test.cjs` and `node --test tests/review.test.cjs`. The review tests run the shared annotation script against a small stub DOM: text normalisation, offset-to-range conversion, selection capture, drafts, confirmation prompts, messages and focus. The editor tests cover source preservation, tokenizer edge cases, UTF-16 spelling marks, revision checks, and shifting marks through edits. Rust GUI tests cover IPC parsing, model editing, canonical Copy Path targets, parser-based spelling exclusions, and native spelling ranges. Real WKWebView checks on 2026-10-19 verified reused-editor focus, initial caret position, matching wrapped textarea/overlay geometry with tabs/CJK/emoji, available-space layout, input refresh, and Find exclusions. These checks do not establish a large-document performance budget.

Every commit should be reviewed before starting the next task:

1. Commit the focused change.
2. Run the review workflow described in the [code review guide](docs/code-reviewer.md) against that commit's diff.
3. Write the review output as `review-<identifier>.md`.
4. Address all valid critical and major findings immediately.
5. Amend the original commit with the fixes before proceeding.

Minor findings may be fixed immediately, explicitly deferred in the review file, or turned into follow-up work.

## For agents

Load the `markview` skill ([skills/markview/SKILL.md](skills/markview/SKILL.md)) before running `markview`. It holds the workflow for each task, and this section holds the reference it points to.

### Agent skill

The repo ships a `markview` agent skill ([skills/markview/SKILL.md](skills/markview/SKILL.md)) that teaches a coding agent to request a human verdict or serve a Markdown directory as a browsable local site. For ordinary serving, it installs the CLI if missing, checks for servers already running, starts `markview --serve --recurse --daemon --port 0` from `/tmp/.markview`, checks the URL, and reports how to stop the server.

Install the published repository version with the [skills CLI](https://github.com/vercel-labs/skills):

```sh
npx skills add baldwinmatt/markview
```

The skills CLI installs into the current project by default; add `--global` for a user-wide installation. Unpushed changes in this checkout are available through the repository install command only after they are pushed.

To use this checkout immediately, copy its contents by hand, for example for Claude Code:

```sh
mkdir -p ~/.claude/skills/markview
cp -R skills/markview/. ~/.claude/skills/markview/
```

### Agent HTTP API

Every running serve or review session exposes a JSON API at
`/_markview/api/v1` on its existing loopback URL. Reads need no token. The
API uses the server's document allowlist and requires a `Host` of
`localhost:<port>` or `127.0.0.1:<port>`.

| Method and path relative to the API base | Response or operation |
| --- | --- |
| `GET /documents` | `api_version` (`1`), `mode`, `documents` in served order, each with its `route`, `default_document` (a route), and the `can_annotate` and `can_finish` flags. |
| `GET /document?doc=…` | `route`, current `title`, raw `markdown`, `source_revision`, and `projected_text` for anchoring comments. Sends an `ETag`. |
| `GET /annotations?doc=…` | `source_revision`, `store_revision`, and `annotations`, open and resolved. Each has `id`, `status`, `body`, `quote`, `lines`, `section`, `attached`, `range` and `client_id`. |
| `POST /annotations` | Add, edit, resolve or delete a saved comment. Returns the updated annotation response. |
| `GET /review` | In `--review`, returns `review_revision`, the number of open `comments`, the number of `documents` with open comments, and `finished` (`false`). |
| `POST /review` | In `--review`, submit a collection verdict. Returns `{"finished":true}` and completes the waiting CLI command. |

Use the route as returned by the catalog, then encode it as a query or form
value. For example, the route `/Release%20notes.md` becomes
`doc=%2FRelease%2520notes.md`. The route `/` selects the default document.

```sh
API=http://localhost:7878/_markview/api/v1
curl -sS --fail-with-body "$API/documents"
curl -sS --fail-with-body -G --data-urlencode 'doc=/Release%20notes.md' "$API/document"
```

Plain `curl -f` throws away the body of an error, which is where the reason
is. Use `--fail-with-body` (curl 7.76 or later), or print the status with
`-w '%{http_code}'`, so a refused request still shows its `{"error":"<message>"}`.

#### Writing

To enable API writes, start the server with `MARKVIEW_API_TOKEN` set to a
random 64-character lowercase hex string (for example, generate it with
`openssl rand -hex 32`). Use `--serve --annotate` for comments or
`--review` for comments and a verdict. Give the agent the server URL and
token. All POST requests use `Authorization: Bearer <token>` and
`application/x-www-form-urlencoded` bodies. An empty variable counts as unset;
any other malformed value stops the server at startup.

The token protects against local web attackers: a hostile page in your
browser, DNS rebinding and other sites' scripts, none of which can read it
or send it. Other processes of the same user are out of scope, since they can
read the server's environment and your files anyway. Because every server
started with the variable accepts it, and it authorizes the human verdict,
generate a fresh token for each run, for example
`MARKVIEW_API_TOKEN=$(openssl rand -hex 32) markview --review docs/`. A token
with fewer than 8 distinct digits (all zeros, a repeated pair) is refused at
startup.

The catalog's `mode` is `serve`, `annotate` or `review`, so a client can tell
a read-only `--serve` from a `--review` that has no token.

`can_annotate` and `can_finish` report what this server accepts from the
caller: `can_annotate` is `true` when a credential was configured and the
server runs with `--annotate` or `--review`, and `can_finish` additionally
needs `--review`. A server in `--review` mode without a token reports both as
`false`, because it has no way to accept an API write.

| Operation | Form fields |
| --- | --- |
| Add a document comment | `op=add`, `doc`, `body`, `source_revision` from the document response; optionally `client_id` and `store_revision` |
| Add an anchored comment | The same fields plus `quote`, `start`, `end` |
| Edit a comment | `op=edit`, `doc`, `id`, `body`, `store_revision` from the annotations response |
| Resolve or reopen a comment | `op=status`, `doc`, `id`, `status=resolved` or `status=open`, `store_revision` |
| Delete a comment | `op=delete`, `doc`, `id`, `store_revision` |
| Submit a verdict | `op=finish`, `doc`, `source_revision` from that document, `review_revision` from the collection summary, and `verdict=approved` or `verdict=changes` |

An `id` is a string such as `"a1"`; send it back as `id=a1`. `quote`, `lines`,
`section` and `range` are `null` for a whole-document comment. A
`body` is at most 10,000 characters and a `quote` at most 1,000; a whole form
is at most 160 KiB.

```sh
curl -sS --fail-with-body "$API/annotations" \
  -H "Authorization: Bearer $MARKVIEW_API_TOKEN" \
  --data-urlencode 'op=add' \
  --data-urlencode 'doc=/Release%20notes.md' \
  --data-urlencode 'body=Please include the rollback steps.' \
  --data-urlencode "source_revision=$SOURCE_REVISION"
```

#### Anchoring a comment

Select a substring of `projected_text` and send it as `quote`. To get its
offsets, count Unicode scalar values of `projected_text` and skip every
scalar that is Unicode `White_Space`, which is exactly what Rust's
`char::is_whitespace` skips: not Python's `str.isspace` and not JavaScript's
`\s`, which disagree about some characters. The range `[start, end)` is
zero-based and half-open over the scalars that are left. Returned `range` uses
the same offsets, and `lines` holds the first and last source line, 1-based
and inclusive.

For example, the document `alpha\u001fbeta gamma` (U+001F is not
`White_Space`, so it is counted) has `projected_text` `alpha\u001fbeta gamma`,
and `gamma` is `[10, 15)`. A count that treats U+001F as whitespace gets
`[9, 14)` and is refused with `400`.

`markdown` and `projected_text` can differ: the text is the rendered
document, without markup, and source repairs (such as mojibake or a byte-order
mark) apply to it. Always quote from `projected_text`, never from `markdown`.

#### Revisions, conditional requests and retries

`GET /document` sends `ETag: "<source_revision>"`, and a request with a
matching `If-None-Match` is answered `304` with no body. The response is
`Cache-Control: no-cache`, so a cache may keep it but revalidates.

Every add names the `source_revision` it was written against, and every
edit, status change and delete names the `store_revision` it read. A stale
revision is `409`: fetch the document or annotations again and decide again.

An add can lose its response, and the first attempt may still be applied.
To retry safely, send `client_id` (1-64 letters, digits or `. _ : -`) with the
add. The server saves it with the comment and returns it as `client_id` in the
annotations. A repeated `client_id` changes nothing and answers `200` with the
current annotations, even if the document or store changed since the first
attempt, so the same finding is only added once. An add may also send
`store_revision` to be refused with `409` when the store changed since that
revision.

#### Errors

A refused request has a JSON body `{"error":"<message>"}`, with `"finished":true`
added when the review already has a verdict.

| Status | Meaning |
| --- | --- |
| `400` | The request is malformed: bad form fields, a missing or empty revision, a quote that does not match its range, an oversized body or field, or a bad `client_id`. |
| `403` | The `Host` is not loopback, API writes are disabled on this server, or the bearer token is missing or wrong. |
| `404` | The route does not exist or this server does not offer it (for example `/review` outside `--review`), whatever the method; or the document is not served or can no longer be found. |
| `405` | The route exists but not for that method. |
| `409` | A revision is stale, the store or collection changed, or the review is already finished. |
| `413` | `GET /document` was asked for a file over 16 MiB. |
| `500` | A served document or store cannot be read (the message names the document and the cause, never a path). |

A verdict covers the entire collection. For `verdict=changes`, save at least
one open comment first. For either verdict, fetch the collection summary
after saving comments, then verify that each document still has the
`source_revision` you reviewed before submitting. After a verdict, `GET /review`
returns exactly `{"finished":true}` and every write is `409` with
`"finished":true`.

### Mermaid in agent workflows

A `mermaid` fence is source text in `markdown` and `projected_text`, so quote
diagram text from `projected_text` like any other text. The API has no
whole-diagram comment: anchor a comment on the diagram's own source lines.
The browser renders diagrams, so the server cannot tell you whether one is
valid. Ask the reviewer, or check the page, before calling a diagram correct.
