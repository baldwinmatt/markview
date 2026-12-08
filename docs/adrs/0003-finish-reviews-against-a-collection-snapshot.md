# Finish foreground reviews against a collection snapshot

A review verdict covers the entire served collection, including saved comments from before the session. Capture the served routes and their source and store revisions when accepting the verdict, and derive both counts and output from the same captured data. If the confirmed revision has changed, keep the session open so the reviewer can confirm the updated collection.

The foreground command prints the accepted verdict and comments to stdout without storing review rounds. Finish coordinates with rescans and mutations in the review process. External edits can still happen independently, so the final revision recheck detects observed changes without promising a cross-file transaction.
