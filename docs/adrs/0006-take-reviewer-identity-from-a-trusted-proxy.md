# Take reviewer identity from a trusted proxy header

Reviews shared through a tunnel need to say who wrote what and to limit who may decide. markview takes the reviewer's email from a header named by `--trust-user-header` and never signs anyone in itself: its own accounts or invite links would mean storing credentials in a local viewer, for a job an authenticating proxy already does. Trust is off unless named, because a proxy that does not overwrite the header lets anyone claim any identity.

Behind such a proxy every request looks like it comes from loopback, so a request without the header is not assumed to be the owner. The owner is recognised by `--owner` through the proxy, and locally by a cookie that a link printed at startup hands out once. A proxy that stops sending the header therefore leaves visitors read-only instead of giving them control.

Roles are command-line flags, not a policy file, which the agent under review could edit and which would commit reviewers' emails. Comment files record a display name and a keyed hash of the email for the same reason; the key stays in the user's configuration, so ownership does not carry to another machine. The agent API writes as `agent` and cannot give a verdict, since an agent is never a reviewer.

With no trusted header, behaviour is as [separate write credentials](0005-separate-browser-and-agent-write-credentials.md) describes.
