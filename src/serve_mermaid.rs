//! Embedded assets for the sandboxed Mermaid renderer in served pages.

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
    (
        "/_markview/mermaid/mermaid-page.js",
        include_str!("serve_mermaid_page.js"),
    ),
];

pub fn asset(request_path: &str) -> Option<(&'static str, &'static [u8])> {
    let path = request_path.split('?').next()?;
    ASSETS
        .iter()
        .find(|(route, _)| *route == path)
        .map(|(_, body)| ("text/javascript; charset=utf-8", body.as_bytes()))
}
