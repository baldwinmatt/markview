# Vendored Mermaid browser bundle

Markview embeds the complete, unmodified `dist/mermaid.min.js` browser bundle
from the Mermaid 12.4.1 npm release. The standard Cargo build and install use
these checked-in bytes. Upstream JavaScript tooling is only needed when
developing Mermaid itself.

| Input | Pin |
| --- | --- |
| Upstream release | [Mermaid 12.4.1](https://github.com/mermaid-js/mermaid/releases/tag/mermaid%4012.4.1) |
| npm archive | [mermaid-12.4.1.tgz](https://registry.npmjs.org/mermaid/-/mermaid-12.4.1.tgz) |
| Archive SHA-512 | `f2e08b0927a8c3e37a0ab373001e7895b3458a90b50ce3d765e39379295fbc968d528860d00f5e79b989371b38224fcec840ea985dad86fc82ce4c2498d9d3b6` |
| Bundle SHA-256 | `9b5293fd4b93ee841010d1089147c585d2a29a7f9605070d2a0d8d3c32f90820` |

To reproduce the vendored bundle, download the pinned npm archive, verify its
SHA-512, and extract `package/dist/mermaid.min.js` from it. Verify the
extracted SHA-256 above. Copy `package/LICENSE` from the same archive. The
checked-in [third-party notices](THIRD_PARTY_NOTICES) include the upstream
`package/THIRD_PARTY_NOTICES` and the licenses of the packages in the
prebuilt browser bundle. The installed CLI prints both license files with
`markview --third-party-notices`.

## Updating the pin

1. Review the upstream release notes, security advisories, and license changes
   for Mermaid and its bundled dependencies. The npm archive's
   `package/dist/mermaid.min.js.map` identifies the bundled source versions.
   Inspect the embedded parser chunks for packages already bundled into
   the parser and review the bundle's retained attributions.
2. Update the exact release, archive URL, and both checksums. Regenerate the
   checked-in assets from the new verified archive. Update the bundled
   notices and source availability links from the exact packages in the
   new build.
3. Pass the installed CLI offline check and the full Mermaid browser
   acceptance suite before merging the upgrade. CI installs the CLI with
   `cargo install --locked --path .` and runs the full browser suite against
   it in each mode. The test starts the installed CLI outside the checkout
   with a clean browser profile. The Linux network namespace enables only
   loopback, and Chrome Developer Tools records requests attempted by the
   page and isolated renderer, including blocked requests.

For a separately packaged CLI, run the same suite against that package's
installed executable before publishing. On Linux with Node 22, Chrome or
Chromium, and permission to create a network namespace, run
`sh tests/mermaid-offline.sh /absolute/path/to/installed/markview`.
Set `MARKVIEW_BROWSER` if the browser is outside the standard search path.
The GUI-only macOS ZIP is outside this release gate.
