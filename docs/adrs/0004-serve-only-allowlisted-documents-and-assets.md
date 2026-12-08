# Serve only allowlisted documents and assets

Use the selected documents as the page allowlist and their validated relative Markdown references as the asset allowlist, confined to the canonical serve root. The root defines where paths may resolve. The allowlists define what can actually be served, so choosing files with a shared ancestor does not expose other nearby files.

A relative Markdown link can navigate to a document already in the collection. Following links never expands collection membership, keeping explicit file selection and opt-in recursive discovery meaningful. Reserve `/_markview/` for internal routes and keep the annotation store outside the served file surface.
