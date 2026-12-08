# Store annotations in shared Markdown sidecars

Reviewers and agents need persistent comments they can read and edit with ordinary tools while leaving the source document untouched. Use one Markdown sidecar per canonical document under `.markview/annotations/`, mirroring its path relative to the nearest existing store, nearest Git root, or document directory in that order. The CLI, browser and macOS Preview share the resolver so the same document has one store even when opened through different entry points.

Markview writers serialize changes with a persistent per-document lock and commit by atomic replacement or removal. Direct editors can work without Markview and without taking that lock. A final comparison detects observed external changes, but a direct edit can still race the commit.
