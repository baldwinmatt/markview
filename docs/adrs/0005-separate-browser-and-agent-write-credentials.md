# Separate browser and agent write credentials

Serve is read-only by default. In write-enabled modes, browser requests use a random per-process page token and agent API requests use a separately configured `MARKVIEW_API_TOKEN` bearer credential. Both surfaces check the loopback Host, and a verdict requires review mode. The API credential is supplied directly to the agent, so a client needs neither the rendered page nor its browser token.

The threat model covers hostile pages, DNS rebinding and other sites' scripts. Other processes running as the same user can read local files and process environments and are outside that boundary. See the [Agent HTTP API](../../README.md#agent-http-api) for the credential contract.
