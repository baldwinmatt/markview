//! Embedded assets for the sandboxed Mermaid renderer in served pages.

use std::sync::OnceLock;

const PAGE: &str = "/_markview/mermaid/mermaid-page.js";

pub const NOTICES: &str = concat!(
    "Mermaid license\n\n",
    include_str!("../assets/mermaid/LICENSE"),
    "\n",
    include_str!("../assets/mermaid/THIRD_PARTY_NOTICES"),
);

const ASSETS: [(&str, &str); 3] = [
    (
        "/_markview/mermaid/mermaid.js",
        include_str!("../assets/mermaid/mermaid.min.js"),
    ),
    (
        "/_markview/mermaid/mermaid-frame.js",
        include_str!("serve_mermaid_frame.js"),
    ),
    (PAGE, include_str!("serve_mermaid_page.js")),
];

fn version() -> &'static str {
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION
        .get_or_init(|| markview::annotations::revision(&ASSETS.map(|(_, body)| body.as_bytes())))
}

pub fn page_url() -> String {
    format!("{PAGE}?v={}", version())
}

pub fn asset(request_path: &str) -> Option<(&'static str, &'static [u8])> {
    let (path, requested_version) = request_path.split_once("?v=")?;
    if !path.starts_with("/_markview/mermaid/") || requested_version != version() {
        return None;
    }
    ASSETS
        .iter()
        .find(|(route, _)| *route == path)
        .map(|(_, body)| ("text/javascript; charset=utf-8", body.as_bytes()))
}
