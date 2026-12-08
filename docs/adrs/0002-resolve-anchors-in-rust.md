# Resolve rendered-text anchors in Rust

Reviewers select rendered text, but comments need reproducible source locations across browser, macOS Preview and agent clients. Resolve selections against a projection built from the same prepared input and parser events as the HTML renderer. Clients send revision-bound ranges measured in non-whitespace Unicode scalars, and Rust derives the source location and resolves the stored quote and context after edits.

If the quote is missing or multiple candidates remain equally plausible, keep the comment detached with its last-known location. This preserves feedback without highlighting the wrong passage and lets the comment reattach when a unique match returns.
