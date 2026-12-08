//! Embedded assets for the sandboxed Mermaid renderer in served pages.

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

pub fn hook(html: &str, nonce_attr: &str) -> String {
    if !html.contains(r#"<code class="language-mermaid">"#) {
        return String::new();
    }
    format!(r#"<script{nonce_attr} defer src="/_markview/mermaid/mermaid-page.js"></script>"#)
}
