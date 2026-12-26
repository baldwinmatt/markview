pub mod annotations;

use std::path::{Path, PathBuf};

use pulldown_cmark::{
    html, BlockQuoteKind, CodeBlockKind, CowStr, Event, HeadingLevel, Options, Parser, Tag, TagEnd,
};

/// Page colours in every HTML frontend, as the light and dark themes set them.
pub const THEME_LIGHT_VARIABLES: &str = r#"  --bg: #f8f7f4;
  --fg: #242220;
  --muted: #68625c;
  --rule: #d8d2ca;
  --accent: #0f766e;
  --accent-fg: #ffffff;
  --code-bg: #ebe6de;
  --quote-bg: #f1ede7;
  --surface: #fffdf9;"#;
pub const THEME_DARK_VARIABLES: &str = r#"  --bg: #181715;
  --fg: #eeeae4;
  --muted: #aaa39a;
  --rule: #39342f;
  --accent: #5eead4;
  --accent-fg: #10201d;
  --code-bg: #25221f;
  --quote-bg: #211f1c;
  --surface: #1f1d1a;"#;

/// Light-theme palette for diff rows in every HTML frontend.
pub const DIFF_LIGHT_VARIABLES: &str = r#"  --diff-add-bg: #dafbe1;
  --diff-add-fg: #116329;
  --diff-del-bg: #ffebe9;
  --diff-del-fg: #82071e;
  --diff-hunk-bg: #ddf4ff;
  --diff-hunk-fg: #0550ae;"#;

/// Dark-theme palette for diff rows in every HTML frontend.
pub const DIFF_DARK_VARIABLES: &str = r#"  --diff-add-bg: #033a16;
  --diff-add-fg: #aff5b4;
  --diff-del-bg: #67060c;
  --diff-del-fg: #ffdcd7;
  --diff-hunk-bg: #0c2d6b;
  --diff-hunk-fg: #a5d6ff;"#;

/// Shared diff layout and colours. Headers inherit the surrounding code colour.
pub const DIFF_RULES: &str = r#"pre.diff { padding: 1rem 0; }
pre.diff code { display: block; width: max-content; min-width: 100%; line-height: calc(1.65em / 0.92); }
.diff-line { display: block; min-width: 100%; padding: 0 1rem; }
.diff-addition { background: var(--diff-add-bg); color: var(--diff-add-fg); }
.diff-deletion { background: var(--diff-del-bg); color: var(--diff-del-fg); }
.diff-hunk { background: var(--diff-hunk-bg); color: var(--diff-hunk-fg); }
.diff-header { color: inherit; font-weight: 700; }"#;

/// Neutral diff colours for printing, independent of the selected screen theme.
pub const DIFF_PRINT_RULES: &str =
    ".diff-addition, .diff-deletion, .diff-hunk, .diff-header { background: none; color: #000; }";

pub const ALERT_LIGHT_VARIABLES: &str = r#"  --alert-note: #0969da;
  --alert-tip: #1a7f37;
  --alert-important: #8250df;
  --alert-warning: #9a6700;
  --alert-caution: #cf222e;"#;

pub const ALERT_DARK_VARIABLES: &str = r#"  --alert-note: #58a6ff;
  --alert-tip: #3fb950;
  --alert-important: #a371f7;
  --alert-warning: #d29922;
  --alert-caution: #f85149;"#;

pub const ALERT_RULES: &str = r#"blockquote[class^="markdown-alert-"] {
  border-left-color: var(--alert-accent);
  color: var(--fg);
}
.markdown-alert-note { --alert-accent: var(--alert-note); }
.markdown-alert-tip { --alert-accent: var(--alert-tip); }
.markdown-alert-important { --alert-accent: var(--alert-important); }
.markdown-alert-warning { --alert-accent: var(--alert-warning); }
.markdown-alert-caution { --alert-accent: var(--alert-caution); }
.markdown-alert-title { color: var(--alert-accent); }
@media print {
  blockquote[class^="markdown-alert-"] { border-left: 4px solid #000; background: none; }
  .markdown-alert-title { color: #000; }
}"#;

fn alert_title(kind: BlockQuoteKind) -> &'static str {
    match kind {
        BlockQuoteKind::Note => "Note",
        BlockQuoteKind::Tip => "Tip",
        BlockQuoteKind::Important => "Important",
        BlockQuoteKind::Warning => "Warning",
        BlockQuoteKind::Caution => "Caution",
    }
}

const RESET: &str = "\x1b[0m";
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const ITALIC: &str = "\x1b[3m";
const UNDERLINE: &str = "\x1b[4m";
const CYAN: &str = "\x1b[36m";
const GREEN: &str = "\x1b[32m";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TerminalStyle {
    Bold,
    Dim,
    Italic,
    Underline,
    Cyan,
    Green,
}

impl TerminalStyle {
    fn code(self) -> &'static str {
        match self {
            Self::Bold => BOLD,
            Self::Dim => DIM,
            Self::Italic => ITALIC,
            Self::Underline => UNDERLINE,
            Self::Cyan => CYAN,
            Self::Green => GREEN,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderOptions {
    pub color: bool,
    pub width: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemePreference {
    System,
    Light,
    Dark,
}

impl ThemePreference {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }
}

impl std::str::FromStr for ThemePreference {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "system" => Ok(Self::System),
            "light" => Ok(Self::Light),
            "dark" => Ok(Self::Dark),
            _ => Err(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiPreferences {
    pub theme: ThemePreference,
    pub sidebar_visible: bool,
    pub auto_refresh: bool,
    pub single_key_shortcuts: bool,
    pub window_width: u32,
    pub window_height: u32,
    pub recent_files: Vec<PathBuf>,
    pub last_open_files: Vec<PathBuf>,
    pub active_file: Option<PathBuf>,
}

impl Default for GuiPreferences {
    fn default() -> Self {
        Self {
            theme: ThemePreference::System,
            sidebar_visible: true,
            auto_refresh: true,
            single_key_shortcuts: true,
            window_width: 980,
            window_height: 760,
            recent_files: Vec::new(),
            last_open_files: Vec::new(),
            active_file: None,
        }
    }
}

impl GuiPreferences {
    pub fn parse(source: &str) -> Self {
        let mut preferences = Self::default();

        for line in source.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match key {
                "theme" => {
                    if let Ok(theme) = value.parse() {
                        preferences.theme = theme;
                    }
                }
                "sidebar_visible" => preferences.sidebar_visible = parse_bool(value, true),
                "auto_refresh" => preferences.auto_refresh = parse_bool(value, true),
                "single_key_shortcuts" => {
                    preferences.single_key_shortcuts = parse_bool(value, true)
                }
                "window_width" => {
                    preferences.window_width = parse_dimension(value, preferences.window_width);
                }
                "window_height" => {
                    preferences.window_height = parse_dimension(value, preferences.window_height);
                }
                "recent" => {
                    push_unique_path(&mut preferences.recent_files, unescape_pref_value(value))
                }
                "last_open" => {
                    push_unique_path(&mut preferences.last_open_files, unescape_pref_value(value));
                }
                "active" => {
                    let path = unescape_pref_value(value);
                    if !path.as_os_str().is_empty() {
                        preferences.active_file = Some(path);
                    }
                }
                _ => {}
            }
        }

        preferences
    }

    pub fn serialize(&self) -> String {
        let mut output = String::new();
        output.push_str("theme=");
        output.push_str(self.theme.as_str());
        output.push('\n');
        output.push_str("sidebar_visible=");
        output.push_str(if self.sidebar_visible {
            "true"
        } else {
            "false"
        });
        output.push('\n');
        output.push_str("auto_refresh=");
        output.push_str(if self.auto_refresh { "true" } else { "false" });
        output.push('\n');
        output.push_str(&format!(
            "single_key_shortcuts={}\n",
            self.single_key_shortcuts
        ));
        output.push_str(&format!("window_width={}\n", self.window_width));
        output.push_str(&format!("window_height={}\n", self.window_height));
        for path in &self.recent_files {
            output.push_str("recent=");
            output.push_str(&escape_pref_value(&path.to_string_lossy()));
            output.push('\n');
        }
        for path in &self.last_open_files {
            output.push_str("last_open=");
            output.push_str(&escape_pref_value(&path.to_string_lossy()));
            output.push('\n');
        }
        if let Some(path) = &self.active_file {
            output.push_str("active=");
            output.push_str(&escape_pref_value(&path.to_string_lossy()));
            output.push('\n');
        }
        output
    }

    pub fn record_open_files<I>(&mut self, paths: I, active: Option<&Path>)
    where
        I: IntoIterator<Item = PathBuf>,
    {
        self.last_open_files.clear();
        for path in paths {
            push_unique_path(&mut self.last_open_files, path.clone());
            push_recent_path(&mut self.recent_files, path);
        }
        self.active_file = active.map(Path::to_path_buf);
    }
}

fn parse_bool(value: &str, default: bool) -> bool {
    match value {
        "true" => true,
        "false" => false,
        _ => default,
    }
}

fn parse_dimension(value: &str, default: u32) -> u32 {
    value
        .parse::<u32>()
        .ok()
        .filter(|dimension| (320..=4096).contains(dimension))
        .unwrap_or(default)
}

fn push_unique_path(paths: &mut Vec<PathBuf>, path: PathBuf) {
    if !path.as_os_str().is_empty() && !paths.iter().any(|known| known == &path) {
        paths.push(path);
    }
}

fn push_recent_path(paths: &mut Vec<PathBuf>, path: PathBuf) {
    paths.retain(|known| known != &path);
    paths.insert(0, path);
    paths.truncate(10);
}

fn escape_pref_value(value: &str) -> String {
    value.replace('\\', "\\\\").replace('\n', "\\n")
}

fn unescape_pref_value(value: &str) -> PathBuf {
    let mut output = String::new();
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => output.push('\n'),
                Some('\\') => output.push('\\'),
                Some(other) => {
                    output.push('\\');
                    output.push(other);
                }
                None => output.push('\\'),
            }
        } else {
            output.push(ch);
        }
    }
    PathBuf::from(output)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkdownDocument {
    source: String,
    title: String,
}

impl MarkdownDocument {
    pub fn new(source: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            title: "Untitled Markdown".to_owned(),
        }
    }

    pub fn with_title(source: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            title: title.into(),
        }
    }

    pub fn from_path(source: impl Into<String>, path: impl AsRef<Path>) -> Self {
        Self::with_title(source, title_from_path(path.as_ref()))
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn set_source(&mut self, source: impl Into<String>) {
        self.source = source.into();
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }
}

fn title_from_path(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Markdown")
        .to_owned()
}

pub trait FrontendRenderer {
    type Output;

    fn render_document(&self, document: &MarkdownDocument) -> Self::Output;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedDocument {
    title: String,
    html: String,
    headings: Vec<HeadingView>,
}

impl RenderedDocument {
    pub fn from_markdown(document: &MarkdownDocument) -> Self {
        render_document_model(document)
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn html(&self) -> &str {
        &self.html
    }

    pub fn headings(&self) -> &[HeadingView] {
        &self.headings
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalRenderer {
    options: RenderOptions,
}

impl TerminalRenderer {
    pub fn new(options: RenderOptions) -> Self {
        Self { options }
    }
}

impl FrontendRenderer for TerminalRenderer {
    type Output = String;

    fn render_document(&self, document: &MarkdownDocument) -> Self::Output {
        render_terminal(document.source(), self.options)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HtmlRenderer;

impl FrontendRenderer for HtmlRenderer {
    type Output = String;

    fn render_document(&self, document: &MarkdownDocument) -> Self::Output {
        render_html_document(&RenderedDocument::from_markdown(document))
    }
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            color: true,
            width: 88,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliError {
    MissingValue(&'static str),
    InvalidWidth(String),
    InvalidPort(String),
    UnknownArgument(String),
    TooManyInputs,
    MissingServeInput,
    LegacyServePortForm,
    AnnotationUsage(&'static str),
    AnnotationConflict(&'static str),
    ReviewConflict(&'static str),
}

impl std::fmt::Display for CliError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ReviewConflict(flag) => write!(f, "--review cannot be combined with {flag}"),
            Self::AnnotationUsage(message) => f.write_str(message),
            Self::AnnotationConflict(flag) => {
                write!(f, "--annotations cannot be combined with {flag}")
            }
            Self::MissingValue(flag) => write!(f, "missing value for {flag}"),
            Self::InvalidWidth(value) => write!(f, "invalid width: {value}"),
            Self::InvalidPort(value) => write!(f, "invalid port: {value}"),
            Self::UnknownArgument(arg) => write!(f, "unknown argument: {arg}"),
            Self::TooManyInputs => write!(f, "expected at most one input file"),
            Self::MissingServeInput => write!(f, "--serve requires an input file or directory"),
            Self::LegacyServePortForm => write!(
                f,
                "the `--serve PORT FILE` form has been replaced by `--serve FILE --port PORT`"
            ),
        }
    }
}

impl std::error::Error for CliError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cli {
    pub input: Option<String>,
    pub inputs: Vec<String>,
    pub options: RenderOptions,
    pub output: OutputFormat,
    pub serve: Option<u16>,
    pub review: Option<u16>,
    pub gate: bool,
    pub no_open: bool,
    pub annotations: bool,
    pub include_resolved: bool,
    pub annotate: bool,
    pub identity: IdentityOptions,
    pub recurse: bool,
    pub open: bool,
    pub daemon: bool,
    pub help: bool,
    pub third_party_notices: bool,
}

/// The reviewer identity flags.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IdentityOptions {
    /// The header an authenticating proxy names the reviewer in.
    pub header: Option<String>,
    pub owner: Option<String>,
    pub default_role: Option<String>,
    /// Reviewers named by email for a role.
    pub commenters: Vec<String>,
    pub approvers: Vec<String>,
}

impl IdentityOptions {
    /// The flags that parse back to these options, for `--daemon`.
    pub fn args(&self) -> impl Iterator<Item = [&str; 2]> {
        let single = [
            ("--trust-user-header", &self.header),
            ("--owner", &self.owner),
            ("--default-role", &self.default_role),
        ]
        .into_iter()
        .filter_map(|(flag, value)| value.as_deref().map(|value| [flag, value]));
        let commenters = self.commenters.iter().map(|email| ["--commenter", email]);
        let approvers = self.approvers.iter().map(|email| ["--approver", email]);
        single.chain(commenters).chain(approvers)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Terminal,
    Html,
}

impl Cli {
    pub fn parse<I, S>(args: I) -> Result<Self, CliError>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let mut options = RenderOptions::default();
        let mut output = OutputFormat::Terminal;
        let mut inputs = Vec::new();
        let mut serve = None;
        let mut serve_port = None;
        let mut saw_serve = false;
        let mut saw_review = false;
        let mut gate = false;
        let mut no_open = false;
        let mut annotations = false;
        let mut include_resolved = false;
        let mut annotate = false;
        let mut identity = IdentityOptions::default();
        let mut recurse = false;
        let mut open = false;
        let mut daemon = false;
        let mut help = false;
        let mut third_party_notices = false;
        let mut saw_width = false;
        let mut args = args.into_iter().map(Into::into);

        while let Some(arg) = args.next() {
            match arg.as_str() {
                "-h" | "--help" => help = true,
                "--third-party-notices" => third_party_notices = true,
                "--annotations" => annotations = true,
                "--include-resolved" => include_resolved = true,
                "--annotate" => annotate = true,
                "--trust-user-header" => {
                    identity.header = Some(
                        args.next()
                            .ok_or(CliError::MissingValue("--trust-user-header"))?,
                    );
                }
                "--owner" => {
                    identity.owner = Some(args.next().ok_or(CliError::MissingValue("--owner"))?)
                }
                "--commenter" => {
                    identity
                        .commenters
                        .push(args.next().ok_or(CliError::MissingValue("--commenter"))?);
                }
                "--approver" => {
                    identity
                        .approvers
                        .push(args.next().ok_or(CliError::MissingValue("--approver"))?);
                }
                "--default-role" => {
                    identity.default_role = Some(
                        args.next()
                            .ok_or(CliError::MissingValue("--default-role"))?,
                    );
                }
                "--review" => saw_review = true,
                "--gate" => gate = true,
                "--no-open" => no_open = true,
                "--html" => output = OutputFormat::Html,
                "--serve" => {
                    saw_serve = true;
                }
                "--recurse" => {
                    recurse = true;
                }
                "--open" => {
                    open = true;
                }
                "--daemon" => {
                    daemon = true;
                }
                "--port" => {
                    let value = args.next().ok_or(CliError::MissingValue("--port"))?;
                    serve_port = Some(parse_port(&value)?);
                }
                _ if arg.starts_with("--port=") => {
                    let value = arg.trim_start_matches("--port=");
                    serve_port = Some(parse_port(value)?);
                }
                "--no-color" => options.color = false,
                "-w" | "--width" => {
                    let value = args.next().ok_or(CliError::MissingValue("--width"))?;
                    options.width = parse_width(&value)?;
                    saw_width = true;
                }
                _ if arg.starts_with("--width=") => {
                    let value = arg.trim_start_matches("--width=");
                    options.width = parse_width(value)?;
                    saw_width = true;
                }
                _ if arg.starts_with("--serve=") => {
                    return Err(CliError::LegacyServePortForm);
                }
                _ if arg.starts_with('-') => return Err(CliError::UnknownArgument(arg)),
                _ => inputs.push(arg),
            }
        }

        if saw_review {
            if let Some((flag, _)) = [
                ("--serve", saw_serve),
                ("--daemon", daemon),
                ("--annotations", annotations),
                ("--include-resolved", include_resolved),
                ("--html", output == OutputFormat::Html),
                ("--open", open),
                ("--annotate", annotate),
            ]
            .into_iter()
            .find(|(_, used)| *used)
            {
                return Err(CliError::ReviewConflict(flag));
            }
            if inputs.is_empty() && !help {
                return Err(CliError::MissingValue("--review"));
            }
        } else if gate {
            return Err(CliError::AnnotationUsage("--gate requires --review"));
        } else if no_open {
            return Err(CliError::AnnotationUsage("--no-open requires --review"));
        }

        if annotations {
            // `--annotations` is its own mode. Name the flag that does not
            // belong before any other check complains about what that flag
            // itself is missing, such as an input for `--serve`.
            let conflict = [
                ("--serve", saw_serve),
                ("--daemon", daemon),
                ("--recurse", recurse),
                ("--open", open),
                ("--port", serve_port.is_some()),
                ("--annotate", annotate),
                ("--html", output == OutputFormat::Html),
                ("--width", saw_width),
            ]
            .into_iter()
            .find(|(_, present)| *present);
            if let Some((flag, _)) = conflict {
                return Err(CliError::AnnotationConflict(flag));
            }
        }

        if saw_serve && inputs.len() > 1 && inputs.first().is_some_and(|input| is_numeric(input)) {
            return Err(CliError::LegacyServePortForm);
        }

        if saw_serve {
            serve = Some(serve_port.unwrap_or(DEFAULT_SERVE_PORT));
        } else if !saw_review && serve_port.is_some() {
            return Err(CliError::UnknownArgument("--port".to_owned()));
        } else if !saw_review && recurse {
            return Err(CliError::UnknownArgument("--recurse".to_owned()));
        } else if open {
            return Err(CliError::UnknownArgument("--open".to_owned()));
        } else if daemon {
            return Err(CliError::UnknownArgument("--daemon".to_owned()));
        }

        if serve.is_some() && inputs.is_empty() && !help {
            return Err(CliError::MissingServeInput);
        }
        if annotate && !saw_serve {
            return Err(CliError::AnnotationUsage("--annotate requires --serve"));
        }
        if identity.header.is_some() && !annotate && !saw_review && !help {
            return Err(CliError::AnnotationUsage(
                "--trust-user-header requires --annotate or --review",
            ));
        }
        let names_roles = identity.owner.is_some()
            || identity.default_role.is_some()
            || !identity.commenters.is_empty()
            || !identity.approvers.is_empty();
        if identity.header.is_none() && names_roles {
            return Err(CliError::AnnotationUsage(
                "--owner, --default-role, --commenter and --approver require --trust-user-header",
            ));
        }
        if include_resolved && !annotations {
            return Err(CliError::AnnotationUsage(
                "--include-resolved requires --annotations",
            ));
        }
        if annotations && inputs.is_empty() && !help {
            return Err(CliError::MissingValue("--annotations"));
        }
        if serve.is_none() && !saw_review && !annotations && inputs.len() > 1 {
            return Err(CliError::TooManyInputs);
        }

        let input = inputs.first().cloned();

        Ok(Self {
            input,
            inputs,
            options,
            output,
            serve,
            review: saw_review.then_some(serve_port.unwrap_or(0)),
            gate,
            no_open,
            annotations,
            include_resolved,
            annotate,
            identity,
            recurse,
            open,
            daemon,
            help,
            third_party_notices,
        })
    }
}

pub const DEFAULT_SERVE_PORT: u16 = 7878;

fn parse_width(value: &str) -> Result<usize, CliError> {
    let width = value
        .parse::<usize>()
        .map_err(|_| CliError::InvalidWidth(value.to_owned()))?;

    if width < 20 {
        return Err(CliError::InvalidWidth(value.to_owned()));
    }

    Ok(width)
}

fn parse_port(value: &str) -> Result<u16, CliError> {
    if !is_numeric(value) || (value.len() > 1 && value.starts_with('0')) {
        return Err(CliError::InvalidPort(value.to_owned()));
    }
    value
        .parse::<u16>()
        .map_err(|_| CliError::InvalidPort(value.to_owned()))
}

fn is_numeric(value: &str) -> bool {
    !value.is_empty() && value.chars().all(|ch| ch.is_ascii_digit())
}

pub fn help() -> &'static str {
    "\
Usage: markview [OPTIONS] [FILE]
       markview --serve [OPTIONS] <FILE>... | <DIR>
       markview --review [--gate] [--no-open] [--port PORT] [--recurse] <FILE>... | <DIR>
       markview --annotations [--include-resolved] <FILE or DIR>...

Renders FILE (or stdin) as Markdown in the terminal or as HTML, or serves
Markdown over HTTP with live reload.

Render options:
      --html             Print a complete HTML document instead of terminal output
  -w, --width <COLUMNS>  Wrap terminal text at COLUMNS (minimum 20, default 88)
      --no-color         Drop ANSI colors, keep bold text attributes

Review options:
      --review           Open an annotatable browser review and wait for a verdict
                         (agents may also comment and decide through the HTTP API,
                         see --annotate)
      --gate             Exit 2 if changes are requested (requires --review)
      --no-open          Skip launching a browser (requires --review)
      --annotations      List open comments for Markdown files or directories
      --include-resolved
                         Include resolved comments after open comments

Reviewer identity (with --annotate or --review):
      --trust-user-header <NAME>
                         Tell reviewers apart by the email in this request header.
                         Only behind a proxy that signs people in and overwrites it
      --owner <EMAIL>    The reviewer who is you
      --default-role <ROLE>
                         viewer (default) or commenter
      --commenter <EMAIL>
                         Let this reviewer comment; repeatable
      --approver <EMAIL> Let this reviewer comment and give the verdict; repeatable

Serve options:
      --annotate         Enable writing review comments from the browser. With
                         MARKVIEW_API_TOKEN set (64 lowercase hex digits), also from
                         the HTTP API at /_markview/api/v1 (see the README)
      --serve            Serve the given files, or the top-level Markdown files of a
                         directory, with navigation between documents
      --port <PORT>      Listen on PORT (serve defaults to 7878, review to any free port)
      --recurse          Discover Markdown files at any depth; takes a single directory
      --open             Open the default browser once the server is ready
      --daemon           Run the server in the background and return immediately;
                         logs go to .markview-serve-<PORT>.log in the current directory

      --third-party-notices
                         Print bundled Mermaid licenses and notices
  -h, --help             Show this help

The server binds to 127.0.0.1, serves only the listed documents and the assets
they reference, and reloads open browser tabs when a served file changes.

Examples:
  markview README.md
  cat notes.md | markview --no-color
  markview --html README.md > README.html
  markview --serve docs/ --port 8080
  markview --serve --recurse --open docs/
"
}

pub fn render(markdown: &str, options: RenderOptions) -> String {
    render_terminal(markdown, options)
}

pub fn render_html(markdown: &str) -> String {
    HtmlRenderer.render_document(&MarkdownDocument::new(markdown))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentTab {
    id: u64,
    path: Option<PathBuf>,
    document: MarkdownDocument,
    editing: bool,
    dirty: bool,
}

impl DocumentTab {
    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn document(&self) -> &MarkdownDocument {
        &self.document
    }

    pub fn title(&self) -> &str {
        self.document.title()
    }

    pub fn is_file_backed(&self) -> bool {
        self.path.is_some()
    }

    pub fn is_editing(&self) -> bool {
        self.editing
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct AppModel {
    tabs: Vec<DocumentTab>,
    active_tab: Option<u64>,
    next_tab_id: u64,
    stale_tabs: Vec<u64>,
    /// Projections and resolved reviews for the tabs' documents. Clones of
    /// the model share it, so a background write warms it for the view.
    review_cache: annotations::ReviewCache,
}

impl AppModel {
    pub fn new() -> Self {
        Self {
            tabs: Vec::new(),
            active_tab: None,
            next_tab_id: 1,
            stale_tabs: Vec::new(),
            review_cache: annotations::ReviewCache::default(),
        }
    }

    pub fn review_cache(&self) -> &annotations::ReviewCache {
        &self.review_cache
    }

    pub fn open_file(&mut self, path: PathBuf, source: String) -> u64 {
        let document = MarkdownDocument::from_path(source, &path);
        self.push_tab(Some(path), document)
    }

    pub fn open_untitled(&mut self, title: impl Into<String>, source: String) -> u64 {
        let document = MarkdownDocument::with_title(source, title);
        self.push_tab(None, document)
    }

    pub fn select(&mut self, id: u64) -> bool {
        if self.tabs.iter().any(|tab| tab.id == id) {
            self.active_tab = Some(id);
            true
        } else {
            false
        }
    }

    pub fn close(&mut self, id: u64) -> bool {
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
            return false;
        };
        let was_active = self.active_tab == Some(id);
        self.tabs.remove(index);
        self.stale_tabs.retain(|stale_id| *stale_id != id);

        if self.tabs.is_empty() {
            self.active_tab = None;
        } else if was_active {
            let next_index = index.min(self.tabs.len() - 1);
            self.active_tab = Some(self.tabs[next_index].id);
        }

        true
    }

    pub fn close_others(&mut self, id: u64) -> bool {
        let others = self.other_tab_ids(id);
        if others.is_empty() && !self.tabs.iter().any(|tab| tab.id == id) {
            return false;
        }
        self.close_ids(others);
        self.active_tab = Some(id);
        true
    }

    pub fn close_to_left(&mut self, id: u64) -> bool {
        if !self.tabs.iter().any(|tab| tab.id == id) {
            return false;
        }
        self.close_ids(self.tab_ids_to_left(id));
        true
    }

    pub fn close_to_right(&mut self, id: u64) -> bool {
        if !self.tabs.iter().any(|tab| tab.id == id) {
            return false;
        }
        self.close_ids(self.tab_ids_to_right(id));
        true
    }

    pub fn other_tab_ids(&self, id: u64) -> Vec<u64> {
        if !self.tabs.iter().any(|tab| tab.id == id) {
            return Vec::new();
        }
        self.tabs
            .iter()
            .map(DocumentTab::id)
            .filter(|tab_id| *tab_id != id)
            .collect()
    }

    pub fn tab_ids_to_left(&self, id: u64) -> Vec<u64> {
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
            return Vec::new();
        };
        self.tabs[..index].iter().map(DocumentTab::id).collect()
    }

    pub fn tab_ids_to_right(&self, id: u64) -> Vec<u64> {
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
            return Vec::new();
        };
        self.tabs[index + 1..].iter().map(DocumentTab::id).collect()
    }

    fn close_ids<I>(&mut self, ids: I)
    where
        I: IntoIterator<Item = u64>,
    {
        for id in ids {
            self.close(id);
        }
    }

    pub fn mark_changed_paths_stale<'a, I>(&mut self, changed_paths: I) -> Vec<u64>
    where
        I: IntoIterator<Item = &'a Path>,
    {
        let changed_paths = changed_paths.into_iter().collect::<Vec<_>>();
        let ids = self
            .tabs
            .iter()
            .filter(|tab| {
                tab.path
                    .as_deref()
                    .is_some_and(|path| changed_paths.contains(&path))
            })
            .map(|tab| tab.id)
            .collect::<Vec<_>>();

        for id in &ids {
            self.mark_stale(*id);
        }

        ids
    }

    pub fn refresh_active<F, E>(&mut self, mut load: F) -> Result<Option<u64>, E>
    where
        F: FnMut(&Path) -> Result<String, E>,
    {
        let Some(id) = self.active_tab else {
            return Ok(None);
        };
        self.refresh_tab(id, &mut load)
    }

    pub fn refresh<F, E>(&mut self, id: u64, mut load: F) -> Result<Option<u64>, E>
    where
        F: FnMut(&Path) -> Result<String, E>,
    {
        self.refresh_tab(id, &mut load)
    }

    pub fn refresh_path<F, E>(&mut self, path: &Path, mut load: F) -> Result<Vec<u64>, E>
    where
        F: FnMut(&Path) -> Result<String, E>,
    {
        let ids = self
            .tabs
            .iter()
            .filter(|tab| tab.path.as_deref() == Some(path))
            .map(|tab| tab.id)
            .collect::<Vec<_>>();

        for id in &ids {
            self.refresh_tab(*id, &mut load)?;
        }

        Ok(ids)
    }

    pub fn refresh_changed_paths<'a, I, F, E>(
        &mut self,
        changed_paths: I,
        mut load: F,
    ) -> Result<Vec<u64>, E>
    where
        I: IntoIterator<Item = &'a Path>,
        F: FnMut(&Path) -> Result<String, E>,
    {
        let changed_paths = changed_paths.into_iter().collect::<Vec<_>>();
        let matching = self
            .tabs
            .iter()
            .filter(|tab| {
                tab.path
                    .as_deref()
                    .is_some_and(|path| changed_paths.contains(&path))
            })
            .map(|tab| (tab.id, tab.dirty))
            .collect::<Vec<_>>();

        let mut refreshed = Vec::new();
        for (id, has_unsaved_edits) in matching {
            if has_unsaved_edits {
                self.mark_stale(id);
            } else {
                self.force_refresh_tab(id, &mut load)?;
                refreshed.push(id);
            }
        }

        Ok(refreshed)
    }

    pub fn refresh_file_backed<F, E>(&mut self, mut load: F) -> Result<Vec<u64>, E>
    where
        F: FnMut(&Path) -> Result<String, E>,
    {
        let ids = self
            .tabs
            .iter()
            .filter(|tab| tab.is_file_backed())
            .map(|tab| tab.id)
            .collect::<Vec<_>>();

        for id in &ids {
            self.refresh_tab(*id, &mut load)?;
        }

        Ok(ids)
    }

    pub fn watched_directories(&self) -> Vec<PathBuf> {
        let mut directories = Vec::new();
        for path in self.watched_paths() {
            if let Some(parent) = path.parent() {
                let directory = if parent.as_os_str().is_empty() {
                    PathBuf::from(".")
                } else {
                    parent.to_path_buf()
                };
                if !directories.iter().any(|known| known == &directory) {
                    directories.push(directory);
                }
            }
        }
        directories
    }

    pub fn tabs(&self) -> &[DocumentTab] {
        &self.tabs
    }

    pub fn tab(&self, id: u64) -> Option<&DocumentTab> {
        self.tabs.iter().find(|tab| tab.id == id)
    }

    /// Selects a tab and enters editing without toggling an existing editor.
    pub fn edit(&mut self, id: u64) -> bool {
        if !self.select(id) {
            return false;
        }
        if !self.tab(id).is_some_and(DocumentTab::is_editing) {
            self.toggle_editing(id);
        }
        true
    }

    pub fn active_tab(&self) -> Option<&DocumentTab> {
        let id = self.active_tab?;
        self.tab(id)
    }

    pub fn active_tab_id(&self) -> Option<u64> {
        self.active_tab
    }

    pub fn is_stale(&self, id: u64) -> bool {
        self.stale_tabs.contains(&id)
    }

    pub fn watched_paths(&self) -> Vec<PathBuf> {
        let mut paths = Vec::new();
        for tab in &self.tabs {
            if let Some(path) = &tab.path {
                if !paths.iter().any(|known| known == path) {
                    paths.push(path.clone());
                }
            }
        }
        paths
    }

    /// Toggles edit mode for `id`, returning the new editing state.
    pub fn toggle_editing(&mut self, id: u64) -> Option<bool> {
        let tab = self.tabs.iter_mut().find(|tab| tab.id == id)?;
        tab.editing = !tab.editing;
        Some(tab.editing)
    }

    /// Replaces the source of `id`'s document and marks it dirty.
    pub fn update_source(&mut self, id: u64, source: String) -> bool {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return false;
        };
        tab.document.set_source(source);
        tab.dirty = true;
        true
    }

    /// Clears the dirty flag for `id`, e.g. after a successful save.
    pub fn mark_saved(&mut self, id: u64) -> bool {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return false;
        };
        tab.dirty = false;
        true
    }

    /// Assigns a file path to a previously untitled tab (Save As).
    pub fn assign_path(&mut self, id: u64, path: PathBuf) -> bool {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return false;
        };
        tab.document.set_title(title_from_path(&path));
        tab.path = Some(path);
        true
    }

    fn push_tab(&mut self, path: Option<PathBuf>, document: MarkdownDocument) -> u64 {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        self.tabs.push(DocumentTab {
            id,
            path,
            document,
            editing: false,
            dirty: false,
        });
        self.active_tab = Some(id);
        self.stale_tabs.retain(|stale_id| *stale_id != id);
        id
    }

    fn mark_stale(&mut self, id: u64) {
        if !self.stale_tabs.contains(&id) {
            self.stale_tabs.push(id);
        }
    }

    fn refresh_tab<F, E>(&mut self, id: u64, load: &mut F) -> Result<Option<u64>, E>
    where
        F: FnMut(&Path) -> Result<String, E>,
    {
        if self
            .tabs
            .iter()
            .find(|tab| tab.id == id)
            .is_some_and(DocumentTab::is_dirty)
        {
            return Ok(None);
        }
        self.force_refresh_tab(id, load)
    }

    pub fn force_refresh<F, E>(&mut self, id: u64, mut load: F) -> Result<Option<u64>, E>
    where
        F: FnMut(&Path) -> Result<String, E>,
    {
        self.force_refresh_tab(id, &mut load)
    }

    pub fn force_refresh_active<F, E>(&mut self, mut load: F) -> Result<Option<u64>, E>
    where
        F: FnMut(&Path) -> Result<String, E>,
    {
        let Some(id) = self.active_tab else {
            return Ok(None);
        };
        self.force_refresh_tab(id, &mut load)
    }

    fn force_refresh_tab<F, E>(&mut self, id: u64, load: &mut F) -> Result<Option<u64>, E>
    where
        F: FnMut(&Path) -> Result<String, E>,
    {
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) else {
            return Ok(None);
        };
        let Some(path) = tab.path.clone() else {
            return Ok(None);
        };
        let source = load(&path)?;
        tab.document = MarkdownDocument::from_path(source, &path);
        tab.editing = false;
        tab.dirty = false;
        self.stale_tabs.retain(|stale_id| *stale_id != id);
        Ok(Some(id))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppView {
    pub tabs: Vec<TabView>,
    pub active_tab_id: Option<u64>,
    pub active_html: String,
    pub active_source: String,
    pub headings: Vec<HeadingView>,
    pub annotation: Option<AnnotationView>,
    pub preferences: GuiPreferences,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnotationView {
    pub key: String,
    pub revision: String,
    pub can_add: bool,
    pub review: Result<annotations::Review, String>,
}

impl AnnotationView {
    /// The annotations of a tab, resolved against the source its preview
    /// shows. `cache` remembers the projection and the result, so pushing
    /// the same tab again does not parse or search the document again.
    pub fn for_tab(tab: &DocumentTab, cache: &annotations::ReviewCache) -> Option<Self> {
        if tab.is_editing() {
            return None;
        }
        let path = tab.path()?;
        let source = tab.document().source();
        let location = annotations::resolve(path);
        let key = location
            .as_ref()
            .map_or(path, |location| location.document.as_path())
            .to_string_lossy()
            .into_owned();
        let review = location
            .map_err(annotations::Error::from)
            .and_then(|location| cache.read(&location, source))
            .map_err(|error| error.to_string());
        Some(Self {
            key,
            revision: annotations::source_revision(source),
            can_add: !tab.is_dirty(),
            review,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabView {
    pub id: u64,
    pub title: String,
    pub path: Option<String>,
    pub stale: bool,
    pub editing: bool,
    pub dirty: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadingView {
    pub level: u8,
    pub title: String,
    pub id: String,
}

pub fn app_view(model: &AppModel) -> AppView {
    app_view_with_preferences(model, GuiPreferences::default())
}

pub fn app_view_with_preferences(model: &AppModel, preferences: GuiPreferences) -> AppView {
    let active_tab = model.active_tab();
    let active_document = active_tab
        .filter(|tab| !tab.is_editing())
        .map(DocumentTab::document)
        .map(RenderedDocument::from_markdown);

    AppView {
        tabs: model
            .tabs()
            .iter()
            .map(|tab| TabView {
                id: tab.id(),
                title: tab.title().to_owned(),
                path: tab.path().map(|path| path.display().to_string()),
                stale: model.is_stale(tab.id()),
                editing: tab.is_editing(),
                dirty: tab.is_dirty(),
            })
            .collect(),
        active_tab_id: model.active_tab_id(),
        active_html: active_document
            .as_ref()
            .map(|document| document.html().to_owned())
            .unwrap_or_else(empty_state_html),
        active_source: model
            .active_tab()
            .map(|tab| tab.document().source().to_owned())
            .unwrap_or_default(),
        headings: active_document
            .map(|document| document.headings().to_vec())
            .unwrap_or_default(),
        annotation: active_tab.and_then(|tab| AnnotationView::for_tab(tab, model.review_cache())),
        preferences,
    }
}

/// What a Markdown destination is used for. A URL that is harmless as an
/// image source can still be unsafe to navigate to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DestinationKind {
    Link,
    Image,
}

impl HtmlRenderer {
    pub fn render_with_destinations(
        &self,
        document: &MarkdownDocument,
        rewrite: impl FnMut(DestinationKind, &str) -> Option<String>,
    ) -> String {
        render_html_document(&render_document_with_destinations(document, rewrite))
    }
}

fn render_document_model(document: &MarkdownDocument) -> RenderedDocument {
    render_document_with_destinations(document, |_, _| None)
}

fn render_document_with_destinations(
    document: &MarkdownDocument,
    mut rewrite: impl FnMut(DestinationKind, &str) -> Option<String>,
) -> RenderedDocument {
    let source = prepare_source(document.source());
    let title = repair_utf8_mojibake(document.title());
    let events = Parser::new_ext(&source, markdown_options())
        .map(sanitize_html_event)
        .map(|mut event| {
            let destination = match &mut event {
                Event::Start(Tag::Link { dest_url, .. }) => Some((DestinationKind::Link, dest_url)),
                Event::Start(Tag::Image { dest_url, .. }) => {
                    Some((DestinationKind::Image, dest_url))
                }
                _ => None,
            };
            if let Some((kind, dest_url)) = destination {
                if let Some(rewritten) = rewrite(kind, dest_url) {
                    *dest_url = rewritten.into();
                }
            }
            event
        })
        .collect::<Vec<_>>();
    let headings = extract_headings(&events);
    let html = render_html_body(&events, &headings);

    RenderedDocument {
        title,
        html,
        headings,
    }
}

pub fn percent_decode(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hi = *bytes.get(index + 1)?;
            let lo = *bytes.get(index + 2)?;
            output.push((hex_value(hi)? << 4) | hex_value(lo)?);
            index += 3;
        } else {
            output.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(output).ok()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// The source text every HTML-facing consumer parses: the renderer and the
/// annotation `TextProjection` must see identical input.
///
/// A browser drops U+0000 from body text, which would shift every annotation
/// offset after it. CommonMark replaces it with U+FFFD, so do that up front.
pub(crate) fn prepare_source(source: &str) -> String {
    repair_utf8_mojibake(source).replace('\0', "\u{fffd}")
}

pub fn repair_utf8_mojibake(value: &str) -> String {
    let mut repaired = value.to_owned();
    for _ in 0..3 {
        let mapped = replace_windows_1252_mojibake(&repaired);
        let decoded = decode_latin1_mojibake(&mapped).unwrap_or_else(|| mapped.clone());
        if decoded == repaired {
            return decoded;
        }
        repaired = decoded;
    }
    repaired
}

fn replace_windows_1252_mojibake(value: &str) -> String {
    let replacements = [
        ("\u{00E2}\u{20AC}\u{201D}", "—"),
        ("\u{00E2}\u{20AC}\u{201C}", "–"),
        ("\u{00E2}\u{20AC}\u{02DC}", "‘"),
        ("\u{00E2}\u{20AC}\u{2122}", "’"),
        ("\u{00E2}\u{20AC}\u{0153}", "“"),
        ("\u{00E2}\u{20AC}\u{009D}", "”"),
        ("\u{00E2}\u{20AC}\u{00A6}", "…"),
    ];
    let mut repaired = value.to_owned();
    for (bad, good) in replacements {
        repaired = repaired.replace(bad, good);
    }
    repaired
}

fn decode_latin1_mojibake(value: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(value.len());
    for ch in value.chars() {
        let codepoint = ch as u32;
        if codepoint > u8::MAX as u32 {
            return None;
        }
        bytes.push(codepoint as u8);
    }
    String::from_utf8(bytes).ok()
}

fn render_html_body(events: &[Event<'_>], headings: &[HeadingView]) -> String {
    let mut body = String::new();
    let mut heading_ids = headings.iter().map(|heading| heading.id.clone());
    let events = events
        .iter()
        .cloned()
        .map(|event| add_heading_id(event, &mut heading_ids));
    let events = highlight_fenced_events(events).flat_map(|event| {
        let title = match event {
            Event::Start(Tag::BlockQuote(Some(kind))) => Some(Event::Html(
                format!(r#"<p class="markdown-alert-title" data-markview-review-exclude><strong>{}</strong></p>"#, alert_title(kind)).into(),
            )),
            _ => None,
        };
        [Some(event), title].into_iter().flatten()
    });
    html::push_html(&mut body, events);
    escape_non_ascii_html(&body)
}

fn highlight_fenced_events<'a>(
    events: impl Iterator<Item = Event<'a>>,
) -> impl Iterator<Item = Event<'a>> {
    let mut events = events;
    let mut after_item_start = false;
    std::iter::from_fn(move || {
        let event = events.next()?;
        let prefix = if after_item_start { "\n" } else { "" };
        after_item_start = matches!(event, Event::Start(Tag::Item));
        if let Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) = &event {
            let language = info.split(' ').next().unwrap_or("");
            let (class, highlight): (&str, fn(&str) -> String) = match language {
                language
                    if ["diff", "patch", "udiff"]
                        .iter()
                        .any(|alias| language.eq_ignore_ascii_case(alias)) =>
                {
                    (" class=\"diff\"", highlight_diff_code)
                }
                #[cfg(feature = "highlight")]
                "rust" | "rs" => ("", highlight_rust_code),
                _ => return Some(event),
            };
            let mut code = String::new();
            for event in events.by_ref() {
                match event {
                    Event::Text(text) => code.push_str(&text),
                    Event::End(TagEnd::CodeBlock) => break,
                    _ => {}
                }
            }
            let escaped = escape_html(&code);
            let rows = highlight(&escaped);
            return Some(Event::Html(
                format!(
                    "{prefix}<pre{class}><code class=\"language-{}\">{rows}</code></pre>\n",
                    escape_html(language)
                )
                .into(),
            ));
        }
        Some(event)
    })
}

fn add_heading_id<'a>(
    event: Event<'a>,
    heading_ids: &mut impl Iterator<Item = String>,
) -> Event<'a> {
    match event {
        Event::Start(Tag::Heading {
            level,
            id: None,
            classes,
            attrs,
        }) => Event::Start(Tag::Heading {
            level,
            id: heading_ids
                .next()
                .map(|id| CowStr::Boxed(id.into_boxed_str())),
            classes,
            attrs,
        }),
        event => event,
    }
}

fn extract_headings(events: &[Event<'_>]) -> Vec<HeadingView> {
    let mut headings = Vec::new();
    let mut active_heading: Option<(u8, String)> = None;
    let mut used_ids = Vec::new();

    for event in events {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                active_heading = Some((heading_level_number(*level), String::new()));
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some((level, title)) = active_heading.take() {
                    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
                    if !title.is_empty() {
                        let id = unique_slug(&title, &mut used_ids);
                        headings.push(HeadingView { level, title, id });
                    }
                }
            }
            Event::Text(text) | Event::Code(text) => {
                if let Some((_, title)) = active_heading.as_mut() {
                    title.push_str(text);
                    title.push(' ');
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                if let Some((_, title)) = active_heading.as_mut() {
                    title.push(' ');
                }
            }
            _ => {}
        }
    }

    headings
}

fn heading_level_number(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

fn unique_slug(title: &str, used_ids: &mut Vec<String>) -> String {
    let base = slugify(title);
    let mut id = base.clone();
    let mut suffix = 2;

    while used_ids.iter().any(|used| used == &id) {
        id = format!("{base}-{suffix}");
        suffix += 1;
    }

    used_ids.push(id.clone());
    id
}

fn slugify(title: &str) -> String {
    let mut slug = String::new();
    let mut previous_dash = false;

    for ch in title.chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
            previous_dash = false;
        } else if !previous_dash && !slug.is_empty() {
            slug.push('-');
            previous_dash = true;
        }
    }

    while slug.ends_with('-') {
        slug.pop();
    }

    if slug.is_empty() {
        "section".to_owned()
    } else {
        slug
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DiffLine {
    Header,
    Hunk,
    Addition,
    Deletion,
    Context,
}

impl DiffLine {
    fn class(self) -> &'static str {
        match self {
            Self::Header => "diff-header",
            Self::Hunk => "diff-hunk",
            Self::Addition => "diff-addition",
            Self::Deletion => "diff-deletion",
            Self::Context => "diff-context",
        }
    }
}

fn classify_diff_lines(code: &str) -> impl Iterator<Item = (DiffLine, &str)> {
    let mut lines = code.split_inclusive('\n').peekable();
    let mut preamble = false;
    std::iter::from_fn(move || {
        let line = lines.next()?;
        let source = line.strip_suffix('\n').unwrap_or(line);
        let kind = if source.starts_with("@@") {
            preamble = false;
            DiffLine::Hunk
        } else {
            if source.starts_with("diff -")
                || source.starts_with("Index: ")
                || (source.starts_with("--- ")
                    && lines.peek().is_some_and(|next| next.starts_with("+++ ")))
            {
                preamble = true;
            }
            if source == "---" || source == "-- " || source == "\\ No newline at end of file" {
                DiffLine::Context
            } else if preamble {
                DiffLine::Header
            } else if source.starts_with('+') {
                DiffLine::Addition
            } else if source.starts_with('-') {
                DiffLine::Deletion
            } else {
                DiffLine::Context
            }
        };
        Some((kind, line))
    })
}

// Preserve escaped text and newlines within highlighted rows.
fn highlight_diff_code(code: &str) -> String {
    let mut highlighted = String::with_capacity(code.len());
    for (kind, line) in classify_diff_lines(code) {
        if kind == DiffLine::Context {
            highlighted.push_str(line);
            continue;
        }
        highlighted.push_str(r#"<span class="diff-line "#);
        highlighted.push_str(kind.class());
        highlighted.push_str(r#"">"#);
        highlighted.push_str(line);
        highlighted.push_str("</span>");
    }
    highlighted
}

#[cfg(feature = "highlight")]
fn highlight_rust_code(code: &str) -> String {
    let mut highlighted = String::with_capacity(code.len());

    for line in code.split_inclusive('\n') {
        let (source, newline) = line
            .strip_suffix('\n')
            .map(|line| (line, "\n"))
            .unwrap_or((line, ""));
        if let Some(comment_start) = source.find("//") {
            highlighted.push_str(&highlight_rust_keywords(&source[..comment_start]));
            highlighted.push_str(r#"<span class="syntax-comment">"#);
            highlighted.push_str(&source[comment_start..]);
            highlighted.push_str("</span>");
        } else {
            highlighted.push_str(&highlight_rust_keywords(source));
        }
        highlighted.push_str(newline);
    }

    highlighted
}

#[cfg(feature = "highlight")]
fn highlight_rust_keywords(source: &str) -> String {
    const KEYWORDS: &[&str] = &[
        "as", "async", "await", "break", "const", "continue", "crate", "else", "enum", "extern",
        "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut",
        "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true",
        "type", "unsafe", "use", "where", "while",
    ];
    let mut highlighted = String::with_capacity(source.len());
    let mut chars = source.char_indices().peekable();

    while let Some((start, ch)) = chars.next() {
        if is_rust_ident_start(ch) {
            let mut end = start + ch.len_utf8();
            while let Some((next, next_ch)) = chars.peek().copied() {
                if is_rust_ident_continue(next_ch) {
                    chars.next();
                    end = next + next_ch.len_utf8();
                } else {
                    break;
                }
            }
            let token = &source[start..end];
            if KEYWORDS.contains(&token) {
                highlighted.push_str(r#"<span class="syntax-keyword">"#);
                highlighted.push_str(token);
                highlighted.push_str("</span>");
            } else {
                highlighted.push_str(token);
            }
        } else {
            highlighted.push(ch);
        }
    }

    highlighted
}

#[cfg(feature = "highlight")]
fn is_rust_ident_start(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphabetic()
}

#[cfg(feature = "highlight")]
fn is_rust_ident_continue(ch: char) -> bool {
    is_rust_ident_start(ch) || ch.is_ascii_digit()
}

fn sanitize_html_event(event: Event<'_>) -> Event<'_> {
    match event {
        Event::Html(html) | Event::InlineHtml(html) => {
            Event::Text(CowStr::Boxed(html.to_string().into_boxed_str()))
        }
        event => event,
    }
}

fn render_terminal(markdown: &str, options: RenderOptions) -> String {
    let parser = Parser::new_ext(markdown, markdown_options());
    let mut renderer = Renderer::new(options);

    for event in parser {
        renderer.event(event);
    }

    renderer.finish()
}

fn render_html_document(document: &RenderedDocument) -> String {
    format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{}</title>
<style>
:root {{
  color-scheme: light dark;
{THEME_LIGHT_VARIABLES}
{DIFF_LIGHT_VARIABLES}
{ALERT_LIGHT_VARIABLES}
}}
@media (prefers-color-scheme: dark) {{
  :root {{
{THEME_DARK_VARIABLES}
{DIFF_DARK_VARIABLES}
{ALERT_DARK_VARIABLES}
  }}
}}
* {{ box-sizing: border-box; }}
body {{
  margin: 0;
  background: var(--bg);
  color: var(--fg);
  font: 16px/1.65 -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
}}
main {{
  width: min(860px, calc(100vw - 48px));
  margin: 0 auto;
  padding: 40px 0 64px;
}}
h1, h2, h3, h4, h5, h6 {{
  line-height: 1.2;
  letter-spacing: 0;
  margin: 1.7em 0 0.55em;
}}
h1 {{ font-size: 2.35rem; margin-top: 0; }}
h2 {{ font-size: 1.7rem; padding-bottom: 0.25rem; border-bottom: 1px solid var(--rule); }}
h3 {{ font-size: 1.28rem; }}
p, ul, ol, blockquote, pre, table {{ margin: 0 0 1.05rem; }}
a {{ color: var(--accent); text-underline-offset: 0.18em; }}
blockquote {{
  border-left: 4px solid var(--accent);
  background: var(--quote-bg);
  margin-left: 0;
  padding: 0.75rem 1rem;
  color: var(--muted);
}}
code {{
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 0.92em;
  background: var(--code-bg);
  border-radius: 5px;
  padding: 0.12em 0.35em;
}}
pre {{
  overflow: auto;
  background: var(--code-bg);
  border: 1px solid var(--rule);
  border-radius: 8px;
  padding: 1rem;
}}
pre code {{ background: transparent; padding: 0; }}
{DIFF_RULES}
{ALERT_RULES}
.syntax-keyword {{ color: var(--accent); font-weight: 700; }}
.syntax-comment {{ color: var(--muted); font-style: italic; }}
table {{
  width: 100%;
  border-collapse: collapse;
  display: block;
  overflow-x: auto;
}}
th, td {{
  border: 1px solid var(--rule);
  padding: 0.45rem 0.65rem;
  text-align: left;
}}
th {{ background: var(--code-bg); }}
img {{ max-width: 100%; height: auto; }}
hr {{ border: 0; border-top: 1px solid var(--rule); margin: 2rem 0; }}
</style>
</head>
<body>
<main>
{}
</main>
</body>
</html>
"#,
        escape_html(document.title()),
        document.html()
    )
}

fn empty_state_html() -> String {
    r#"<section class="empty-state">
  <div class="empty-eyebrow">markview</div>
  <h1>No document open</h1>
  <p>Open a Markdown file, drop one onto this window, or choose a recent file from the toolbar.</p>
  <div class="empty-actions">
    <button class="empty-action primary" type="button" data-action="open">Open Markdown</button>
    <span class="empty-hint">Supports .md, .markdown, and .mdown files</span>
  </div>
</section>"#
        .to_owned()
}

/// Parser options used by serve scanning and the GUI spelling mask.
/// Serve scanning must agree with what the renderer turns into links; this
/// explicit pre-0.13 option set preserves historical scanner behaviour while
/// intentionally declining superscript, subscript, and wikilinks.
pub fn scanner_options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_SMART_PUNCTUATION
        | Options::ENABLE_HEADING_ATTRIBUTES
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | Options::ENABLE_PLUSES_DELIMITED_METADATA_BLOCKS
        | Options::ENABLE_OLD_FOOTNOTES
        | Options::ENABLE_MATH
        | Options::ENABLE_GFM
        | Options::ENABLE_DEFINITION_LIST
}

fn markdown_options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_GFM
}

fn escape_html(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => push_html_char(&mut escaped, ch),
        }
    }
    escaped
}

fn escape_non_ascii_html(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        push_html_char(&mut escaped, ch);
    }
    escaped
}

/// Appends `ch` so a browser decodes exactly `ch`: ASCII as is and other
/// characters as numeric references, except C1 control codes. HTML remaps
/// numeric references in that range through Windows-1252 (`&#133;` becomes an
/// ellipsis), so they keep their UTF-8 spelling and the DOM agrees with the
/// annotation text projection.
fn push_html_char(escaped: &mut String, ch: char) {
    if ch.is_ascii() || ('\u{80}'..='\u{9f}').contains(&ch) {
        escaped.push(ch);
    } else {
        escaped.push_str("&#");
        escaped.push_str(&(ch as u32).to_string());
        escaped.push(';');
    }
}

struct Renderer {
    out: String,
    options: RenderOptions,
    line: String,
    quote_depth: usize,
    list_stack: Vec<ListState>,
    code_block: bool,
    table_depth: usize,
    pending_link: Option<String>,
    pending_space: bool,
}

#[derive(Debug, Clone, Copy)]
struct ListState {
    next: Option<u64>,
}

impl Renderer {
    fn new(options: RenderOptions) -> Self {
        Self {
            out: String::new(),
            options,
            line: String::new(),
            quote_depth: 0,
            list_stack: Vec::new(),
            code_block: false,
            table_depth: 0,
            pending_link: None,
            pending_space: false,
        }
    }

    fn event(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => {
                if self.code_block {
                    self.flush_line();
                    self.write_code(&text);
                } else {
                    self.push_text(&text);
                }
            }
            Event::Code(code) => self.push_styled(&format!("`{code}`"), &[TerminalStyle::Green]),
            Event::Html(html) | Event::InlineHtml(html) => self.push_text(&html),
            Event::SoftBreak => self.push_text(" "),
            Event::HardBreak => self.flush_line(),
            Event::Rule => {
                self.blank();
                self.out.push_str(&"─".repeat(self.options.width.min(80)));
                self.out.push('\n');
                self.blank();
            }
            Event::InlineMath(math) => {
                self.push_styled(&format!("${math}$"), &[TerminalStyle::Green]);
            }
            Event::DisplayMath(math) => {
                self.blank();
                self.push_styled(&format!("$$\n{math}\n$$"), &[TerminalStyle::Green]);
                self.blank();
            }
            Event::FootnoteReference(reference) => self.push_text(&format!("[^{reference}]")),
            Event::TaskListMarker(checked) => {
                self.push_text(if checked { "[x] " } else { "[ ] " });
            }
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph => {}
            Tag::Heading { level, .. } => {
                self.blank();
                self.push_style(TerminalStyle::Bold);
                self.push_style(TerminalStyle::Cyan);
                self.push_text(&heading_prefix(level));
            }
            Tag::BlockQuote(kind) => {
                self.flush_line();
                self.quote_depth += 1;
                if let Some(kind) = kind {
                    self.push_styled(alert_title(kind), &[TerminalStyle::Bold]);
                    self.flush_line();
                }
            }
            Tag::CodeBlock(kind) => {
                self.blank();
                if let CodeBlockKind::Fenced(language) = kind {
                    if !language.is_empty() {
                        self.push_styled(language.as_ref(), &[TerminalStyle::Dim]);
                        self.flush_line();
                    }
                }
                self.code_block = true;
            }
            Tag::List(start) => {
                self.flush_line();
                self.list_stack.push(ListState { next: start });
            }
            Tag::Item => {
                self.flush_line();
                let marker = match self
                    .list_stack
                    .last_mut()
                    .and_then(|state| state.next.as_mut())
                {
                    Some(next) => {
                        let marker = format!("{next}. ");
                        *next += 1;
                        marker
                    }
                    None => "- ".to_owned(),
                };
                self.push_text(&marker);
            }
            Tag::Emphasis => self.push_style(TerminalStyle::Italic),
            Tag::Strong => self.push_style(TerminalStyle::Bold),
            Tag::Strikethrough => self.push_text("~"),
            // markdown_options() omits these flags; enabling them needs a terminal rendering decision.
            Tag::Superscript | Tag::Subscript => {}
            Tag::Link { dest_url, .. } => self.pending_link = Some(dest_url.to_string()),
            Tag::Image {
                title, dest_url, ..
            } => {
                let label = if title.is_empty() {
                    format!("[image: {dest_url}]")
                } else {
                    format!("[image: {title} - {dest_url}]")
                };
                self.push_styled(&label, &[TerminalStyle::Underline]);
            }
            Tag::Table(_) => {
                self.blank();
                self.table_depth += 1;
            }
            Tag::TableHead | Tag::TableRow | Tag::TableCell => {}
            Tag::FootnoteDefinition(name) => {
                self.blank();
                self.push_text(&format!("[^{name}]: "));
            }
            Tag::MetadataBlock(_) => {}
            Tag::HtmlBlock => {}
            Tag::DefinitionList | Tag::DefinitionListTitle | Tag::DefinitionListDefinition => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => {
                self.flush_line();
                self.blank();
            }
            TagEnd::Heading(_) => {
                self.push_reset();
                self.flush_line();
                self.blank();
            }
            TagEnd::BlockQuote(_) => {
                self.flush_line();
                self.quote_depth = self.quote_depth.saturating_sub(1);
            }
            TagEnd::CodeBlock => {
                self.code_block = false;
                self.blank();
            }
            TagEnd::List(_) => {
                self.flush_line();
                self.list_stack.pop();
                self.blank();
            }
            TagEnd::Item => self.flush_line(),
            TagEnd::Emphasis | TagEnd::Strong => self.push_reset(),
            TagEnd::Strikethrough => self.push_text("~"),
            // markdown_options() omits these flags; enabling them needs a terminal rendering decision.
            TagEnd::Superscript | TagEnd::Subscript => {}
            TagEnd::Link => {
                if let Some(dest) = self.pending_link.take() {
                    self.push_styled(&format!(" ({dest})"), &[TerminalStyle::Dim]);
                }
            }
            TagEnd::Image => {}
            TagEnd::Table => {
                self.table_depth = self.table_depth.saturating_sub(1);
                self.blank();
            }
            TagEnd::TableHead | TagEnd::TableRow => self.flush_line(),
            TagEnd::TableCell => self.push_text(" | "),
            TagEnd::FootnoteDefinition => self.blank(),
            TagEnd::MetadataBlock(_) => {}
            TagEnd::HtmlBlock => {}
            TagEnd::DefinitionList
            | TagEnd::DefinitionListTitle
            | TagEnd::DefinitionListDefinition => self.flush_line(),
        }
    }

    fn push_text(&mut self, text: &str) {
        let mut words = text.split_whitespace();
        // The parser hands over an unmatched `[` as a text of its own, and
        // a `!` written right after it starts the next text. Wherever that
        // happens (a paragraph, a list item, a quote at any depth), the two
        // were one word: put the first word back against the bracket, with
        // no space and no line break between them.
        if text.starts_with('!')
            && !self.pending_space
            && last_visible_char(&self.line) == Some('[')
        {
            self.line.push_str(words.next().unwrap_or_default());
        }
        for word in words {
            self.push_word(word);
        }

        self.pending_space = text.chars().last().is_some_and(char::is_whitespace);

        if text.ends_with('\n') {
            self.flush_line();
        }
    }

    fn push_word(&mut self, word: &str) {
        let indent = self.indent();
        let limit = self.options.width.max(indent.len() + 20);
        let has_visible_text = line_has_visible_text(&self.line);
        let projected =
            visible_len(&self.line) + word.chars().count() + usize::from(has_visible_text);

        if projected > limit && has_visible_text {
            self.flush_line();
        }

        if !line_has_visible_text(&self.line) {
            self.line.push_str(&indent);
        } else if !line_ends_with_visible_space(&self.line) && !attaches_to_previous(word) {
            self.line.push(' ');
        }

        self.line.push_str(word);
        self.pending_space = false;
    }

    fn push_style(&mut self, style: TerminalStyle) {
        if self.should_emit_style(style) {
            if self.pending_space && line_has_visible_text(&self.line) && !self.line.ends_with(' ')
            {
                self.line.push(' ');
            }
            self.line.push_str(style.code());
            self.pending_space = false;
        }
    }

    fn push_reset(&mut self) {
        self.line.push_str(RESET);
    }

    fn push_styled(&mut self, text: &str, styles: &[TerminalStyle]) {
        let mut emitted_style = false;
        for style in styles {
            if self.should_emit_style(*style) {
                self.line.push_str(style.code());
                emitted_style = true;
            }
        }
        self.push_text(text);
        if emitted_style {
            self.push_reset();
        }
    }

    fn write_code(&mut self, code: &str) {
        for raw_line in code.lines() {
            let indent = self.indent();
            if self.should_emit_style(TerminalStyle::Dim) {
                self.out.push_str(TerminalStyle::Dim.code());
            }
            self.out.push_str(&indent);
            self.out.push_str("    ");
            self.out.push_str(raw_line);
            if self.should_emit_style(TerminalStyle::Dim) {
                self.out.push_str(RESET);
            }
            self.out.push('\n');
        }
    }

    fn flush_line(&mut self) {
        if line_has_visible_text(&self.line) {
            self.out.push_str(self.line.trim_end());
            self.out.push('\n');
        }
        self.line.clear();
        self.pending_space = false;
    }

    fn blank(&mut self) {
        self.flush_line();
        if !self.out.ends_with("\n\n") {
            self.out.push('\n');
        }
    }

    fn finish(mut self) -> String {
        self.flush_line();
        while self.out.ends_with("\n\n") {
            self.out.pop();
        }
        if !self.out.is_empty() && !self.out.ends_with('\n') {
            self.out.push('\n');
        }
        self.out
    }

    fn indent(&self) -> String {
        let quote = "> ".repeat(self.quote_depth);
        let list = "  ".repeat(self.list_stack.len().saturating_sub(1));
        format!("{quote}{list}")
    }

    fn should_emit_style(&self, style: TerminalStyle) -> bool {
        self.options.color || style == TerminalStyle::Bold
    }
}

fn heading_prefix(level: HeadingLevel) -> String {
    let marks = match level {
        HeadingLevel::H1 => "#",
        HeadingLevel::H2 => "##",
        HeadingLevel::H3 => "###",
        HeadingLevel::H4 => "####",
        HeadingLevel::H5 => "#####",
        HeadingLevel::H6 => "######",
    };
    format!("{marks} ")
}

fn attaches_to_previous(word: &str) -> bool {
    matches!(
        word,
        "." | "," | ":" | ";" | "!" | "?" | ")" | "]" | "}" | "'" | "\""
    )
}

fn line_has_visible_text(line: &str) -> bool {
    visible_len(line) > 0
}

fn line_ends_with_visible_space(line: &str) -> bool {
    last_visible_char(line).is_some_and(char::is_whitespace)
}

fn last_visible_char(line: &str) -> Option<char> {
    visible_chars(line).last()
}

fn visible_len(line: &str) -> usize {
    let mut len = 0;

    for ch in visible_chars(line) {
        if !ch.is_whitespace() || len > 0 {
            len += 1;
        }
    }

    len
}

fn visible_chars(line: &str) -> VisibleChars<'_> {
    VisibleChars {
        chars: line.chars().peekable(),
    }
}

struct VisibleChars<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
}

impl Iterator for VisibleChars<'_> {
    type Item = char;

    fn next(&mut self) -> Option<Self::Item> {
        while let Some(ch) = self.chars.next() {
            if ch == '\x1b' && self.chars.peek() == Some(&'[') {
                self.chars.next();
                for code in self.chars.by_ref() {
                    if code.is_ascii_alphabetic() {
                        break;
                    }
                }
            } else {
                return Some(ch);
            }
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(markdown: &str) -> String {
        render(
            markdown,
            RenderOptions {
                color: false,
                width: 60,
            },
        )
    }

    fn strip_ansi(input: &str) -> String {
        visible_chars(input).collect()
    }

    #[test]
    fn ports_use_canonical_ascii_decimal_including_zero() {
        for value in ["0", "1", "8080", "65535"] {
            assert!(parse_port(value).is_ok());
        }
        for value in [
            "", "00", "000", "08080", "+0", "+8080", "-1", "65536", "８０", " 80",
        ] {
            assert!(parse_port(value).is_err(), "{value}");
        }
    }

    #[test]
    fn context_edit_selects_target_without_toggling_or_losing_draft() {
        let mut model = AppModel::new();
        let target = model.open_untitled("target", "# Original".into());
        let other = model.open_untitled("other", "# Other".into());
        assert_eq!(model.active_tab_id(), Some(other));
        assert!(model.edit(target));
        assert_eq!(model.active_tab_id(), Some(target));
        assert!(model.active_tab().unwrap().is_editing());
        model.update_source(target, "# Unsaved draft".into());
        model.select(other);
        assert!(model.edit(target));
        let tab = model.active_tab().unwrap();
        assert!(tab.is_editing());
        assert!(tab.is_dirty());
        assert_eq!(tab.document().source(), "# Unsaved draft");
        assert!(!model.edit(u64::MAX));
        assert_eq!(model.active_tab_id(), Some(target));
    }

    #[test]
    fn renders_headings_and_paragraphs() {
        let rendered = plain("# Hello\n\nThis is **small** and _fast_.\n");
        let text = strip_ansi(&rendered);

        assert!(text.contains("# Hello\n"));
        assert!(text.contains("This is small and fast."));
    }

    #[test]
    fn renders_links_with_destinations() {
        let rendered = plain("Read [Rust](https://www.rust-lang.org/) today.");

        assert!(rendered.contains("Rust (https://www.rust-lang.org/)"));
    }

    #[test]
    fn renders_ordered_and_unordered_lists() {
        let rendered = plain("- alpha\n- beta\n\n3. third\n4. fourth\n");

        assert!(rendered.contains("- alpha"));
        assert!(rendered.contains("- beta"));
        assert!(rendered.contains("3. third"));
        assert!(rendered.contains("4. fourth"));
    }

    #[test]
    fn wraps_long_text_to_width() {
        let rendered = render(
            "one two three four five six seven eight nine ten",
            RenderOptions {
                color: false,
                width: 24,
            },
        );

        assert!(rendered.lines().all(|line| line.chars().count() <= 24));
        assert!(rendered.lines().count() > 1);
    }

    #[test]
    fn keeps_code_blocks_verbatim() {
        let rendered = plain("```rust\nfn main() {}\n```\n");

        assert!(rendered.contains("rust"));
        assert!(rendered.contains("    fn main() {}"));
    }

    #[test]
    fn parses_cli_defaults() {
        let cli = Cli::parse(["README.md"]).expect("valid args");

        assert_eq!(cli.input.as_deref(), Some("README.md"));
        assert_eq!(cli.inputs, vec!["README.md"]);
        assert_eq!(cli.options, RenderOptions::default());
        assert_eq!(cli.output, OutputFormat::Terminal);
        assert_eq!(cli.serve, None);
        assert!(!cli.help);
    }

    #[test]
    fn parses_cli_options() {
        let cli = Cli::parse(["--html", "--no-color", "--width=40"]).expect("valid args");

        assert_eq!(cli.input, None);
        assert_eq!(
            cli.options,
            RenderOptions {
                color: false,
                width: 40,
            }
        );
        assert_eq!(cli.output, OutputFormat::Html);
        assert_eq!(cli.serve, None);
    }

    #[test]
    fn parses_cli_serve_with_default_port() {
        let cli = Cli::parse(["--serve", "README.md"]).expect("valid serve args");

        assert_eq!(cli.input.as_deref(), Some("README.md"));
        assert_eq!(cli.inputs, vec!["README.md"]);
        assert_eq!(cli.serve, Some(DEFAULT_SERVE_PORT));
    }

    #[test]
    fn parses_cli_serve_with_port_zero_as_any_free_port() {
        let cli = Cli::parse(["--serve", "README.md", "--port", "0"]).expect("valid serve args");

        assert_eq!(cli.serve, Some(0));
    }

    #[test]
    fn parses_cli_serve_with_explicit_port() {
        let cli = Cli::parse(["--serve", "README.md", "--port", "8080"]).expect("valid serve args");

        assert_eq!(cli.input.as_deref(), Some("README.md"));
        assert_eq!(cli.inputs, vec!["README.md"]);
        assert_eq!(cli.serve, Some(8080));
    }

    #[test]
    fn rejects_legacy_serve_port_form() {
        assert_eq!(
            Cli::parse(["--serve", "8080", "README.md"]).expect_err("legacy serve port form"),
            CliError::LegacyServePortForm
        );
    }

    #[test]
    fn rejects_legacy_serve_equals_port_form_with_migration_message() {
        assert_eq!(
            Cli::parse(["--serve=8080", "README.md"]).expect_err("legacy serve=port form"),
            CliError::LegacyServePortForm
        );
    }

    #[test]
    fn accepts_single_numeric_named_serve_input() {
        // "2024" is a single positional argument (e.g. a directory named "2024"),
        // not the legacy `--serve PORT FILE` two-argument form, and must not be
        // misdetected as one just because it happens to be all-digits.
        let cli = Cli::parse(["--serve", "2024"]).expect("valid serve args");

        assert_eq!(cli.inputs, vec!["2024"]);
        assert_eq!(cli.serve, Some(DEFAULT_SERVE_PORT));
    }

    #[test]
    fn rejects_serve_without_input() {
        assert_eq!(
            Cli::parse(["--serve"]).expect_err("missing serve input"),
            CliError::MissingServeInput
        );
    }

    #[test]
    fn rejects_tiny_width() {
        assert_eq!(
            Cli::parse(["--width", "12"]).expect_err("invalid width"),
            CliError::InvalidWidth("12".to_owned())
        );
    }

    #[test]
    fn renders_headings_with_bold_attribute_without_color() {
        let rendered = plain("# Bold title");

        assert!(rendered.contains("\x1b[1m# Bold title\x1b[0m"));
        assert!(!rendered.contains(CYAN));
    }

    #[test]
    fn renders_strong_text_with_bold_attribute_without_color() {
        let rendered = plain("This is **important**.");

        assert!(rendered.contains("This is \x1b[1mimportant\x1b[0m."));
        assert_eq!(strip_ansi(&rendered), "This is important.\n");
    }

    #[test]
    fn no_color_keeps_links_plain() {
        let rendered = plain("[Rust](https://www.rust-lang.org/)");

        assert_eq!(rendered, "Rust (https://www.rust-lang.org/)\n");
    }

    #[test]
    fn html_renderer_displays_raw_html_as_text() {
        let html = render_html("<svg onload=\"window.ipc.postMessage('open')\"></svg>");

        assert!(html.contains("&lt;svg"));
        assert!(html.contains("onload"));
        assert!(!html.contains("<svg onload"));
    }

    #[test]
    fn renders_full_html_document() {
        let document = MarkdownDocument::with_title(
            "# Hello\n\nThis is **rendered** Markdown.",
            "Notes <draft>",
        );
        let html = HtmlRenderer.render_document(&document);

        assert!(html.contains("<title>Notes &lt;draft&gt;</title>"));
        assert!(html.contains(r#"<h1 id="hello">Hello</h1>"#));
        assert!(html.contains("<strong>rendered</strong>"));
        assert!(html.contains("<main>"));
    }

    #[test]
    fn html_renderer_keeps_c1_controls_raw_in_highlighted_code() {
        // A numeric reference such as `&#133;` is remapped through
        // Windows-1252 by the browser, so NEL would become an ellipsis.
        let plain = render_html("```\n+a\u{85}b\u{80}c\n```\n");
        assert!(plain.contains("+a\u{85}b\u{80}c"), "{plain}");
        for language in ["diff", "rust"] {
            let html = render_html(&format!("```{language}\n+a\u{85}b\u{80}c\n```\n"));
            assert!(
                !html.contains("&#133;") && !html.contains("&#128;"),
                "{html}"
            );
            assert!(html.contains("+a\u{85}b\u{80}c"), "{language}: {html}");
        }
    }

    #[test]
    fn html_renderer_serializes_non_ascii_text_as_entities() {
        let document = MarkdownDocument::with_title("# Title — Draft\n\nAlpha — beta", "Doc — One");
        let html = HtmlRenderer.render_document(&document);

        assert!(html.contains("<title>Doc &#8212; One</title>"));
        assert!(html.contains(r#"<h1 id="title-draft">Title &#8212; Draft</h1>"#));
        assert!(html.contains("<p>Alpha &#8212; beta</p>"));
        assert!(!html.contains("Alpha — beta"));
    }

    #[test]
    fn html_renderer_repairs_common_emdash_mojibake() {
        let mojibake_dash = "\u{00E2}\u{0080}\u{0094}";
        let document = MarkdownDocument::with_title(
            format!("# Title {mojibake_dash} Draft\n\nAlpha {mojibake_dash} beta"),
            format!("Doc {mojibake_dash} One"),
        );
        let html = HtmlRenderer.render_document(&document);

        assert!(html.contains("<title>Doc &#8212; One</title>"));
        assert!(html.contains(r#"<h1 id="title-draft">Title &#8212; Draft</h1>"#));
        assert!(html.contains("<p>Alpha &#8212; beta</p>"));
        assert!(!html.contains("&#226;&#128;&#148;"));
    }

    #[test]
    fn html_renderer_adds_heading_ids() {
        let html = render_html("# Intro!\n\n## Intro\n\n### Details");

        assert!(html.contains(r#"<h1 id="intro">Intro!</h1>"#));
        assert!(html.contains(r#"<h2 id="intro-2">Intro</h2>"#));
        assert!(html.contains(r#"<h3 id="details">Details</h3>"#));
    }

    #[test]
    fn terminal_ignores_superscript_and_subscript_event_wrappers() {
        let mut renderer = Renderer::new(RenderOptions {
            color: false,
            width: 80,
        });
        for event in [
            Event::Start(Tag::Paragraph),
            Event::Text("a ".into()),
            Event::Start(Tag::Superscript),
            Event::Text("sup ".into()),
            Event::End(TagEnd::Superscript),
            Event::Text("b ".into()),
            Event::Start(Tag::Subscript),
            Event::Text("sub ".into()),
            Event::End(TagEnd::Subscript),
            Event::Text("c".into()),
            Event::End(TagEnd::Paragraph),
        ] {
            renderer.event(event);
        }
        assert_eq!(renderer.finish(), "a sup b sub c\n");
    }

    #[test]
    fn shipped_options_preserve_script_delimiters_and_literal_wikilinks() {
        let options = RenderOptions {
            color: false,
            width: 80,
        };
        assert_eq!(
            render("a ^sup^ b ~sub~ c", options),
            "a ^sup^ b ~ sub ~ c\n"
        );
        assert_eq!(
            render("See [[Target]] now", options),
            "See [ [ Target]] now\n"
        );
    }

    #[test]
    fn task_markers_follow_gfm_position_and_literal_block_rules() {
        let options = RenderOptions {
            color: false,
            width: 80,
        };
        for (markdown, checkbox, terminal) in [
            (
                "- [ ]\n",
                "<input disabled=\"\" type=\"checkbox\"/>",
                "- []\n",
            ),
            (
                "- [x]\n",
                "<input disabled=\"\" type=\"checkbox\" checked=\"\"/>",
                "- [x]\n",
            ),
        ] {
            assert!(render_html(markdown).contains(checkbox), "{markdown:?}");
            assert_eq!(render(markdown, options), terminal);
        }
        // A task marker at EOF without a final newline stays literal.
        let eof = render_html("- [ ]");
        assert!(eof.contains("<li>[ ]</li>"));
        assert!(!eof.contains("<input"));
        assert_eq!(render("- [ ]", options), "- []\n");

        for (source, escaped, terminal) in [
            ("# h", "# h", "- [] # h\n"),
            ("> q", "&gt; q", "- [] > q\n"),
            ("1. a", "1. a", "- [] 1. a\n"),
            ("---", "---", "- [] ---\n"),
            ("```diff", "```diff", "- [] ``` diff\n"),
        ] {
            let markdown = format!("- [ ] {source}\n");
            assert!(
                render_html(&markdown).contains(&format!(
                    "<ul>\n<li><input disabled=\"\" type=\"checkbox\"/>\n{escaped}</li>\n</ul>"
                )),
                "{markdown}"
            );
            assert_eq!(render(&markdown, options), terminal);
        }
    }

    #[test]
    fn html_renderer_supports_task_lists() {
        let html = render_html("- [x] Done\n- [ ] Later");

        assert!(html.contains(r#"<input disabled="" type="checkbox" checked=""/>"#));
        assert!(html.contains(r#"<input disabled="" type="checkbox"/>"#));
    }

    #[test]
    fn html_renderer_supports_footnotes() {
        let html = render_html("With a note.[^n]\n\n[^n]: Footnote text.");

        assert!(html.contains("Footnote text"));
        assert!(html.contains("footnote"));
    }

    #[test]
    #[allow(clippy::disallowed_methods)]
    fn parser_option_sets_require_explicit_extension_decisions() {
        let declined =
            Options::ENABLE_SUPERSCRIPT | Options::ENABLE_SUBSCRIPT | Options::ENABLE_WIKILINKS;
        assert_eq!(
            Options::all() - markdown_options() - scanner_options(),
            declined
        );
    }

    /// The `<main>` of a rendered page, and the page's stylesheet.
    fn rendered(source: &str) -> (String, String) {
        let html = render_html(source);
        let between = |open: &str, close: &str| {
            let (_, rest) = html.split_once(open).expect(open);
            rest.split_once(close).expect(close).0.trim().to_owned()
        };
        (between("<main>", "</main>"), between("<style>", "</style>"))
    }

    #[test]
    fn github_alerts_render_a_titled_block_that_the_same_page_styles() {
        for (marker, title) in [
            ("NOTE", "Note"),
            ("TIP", "Tip"),
            ("IMPORTANT", "Important"),
            ("WARNING", "Warning"),
            ("CAUTION", "Caution"),
        ] {
            let source = format!("> [!{marker}]\n> Body **text**\n>\n> - Nested\n");
            let kind = marker.to_ascii_lowercase();
            let (main, style) = rendered(&source);
            // The whole block: the marker is gone, the title is generated
            // and kept out of annotations, and the content is ordinary.
            assert_eq!(
                main,
                format!(
                    concat!(
                        "<blockquote class=\"markdown-alert-{kind}\">\n",
                        "<p class=\"markdown-alert-title\" data-markview-review-exclude>",
                        "<strong>{title}</strong></p>\n",
                        "<p>Body <strong>text</strong></p>\n",
                        "<ul>\n<li>Nested</li>\n</ul>\n",
                        "</blockquote>"
                    ),
                    kind = kind,
                    title = title
                )
            );
            // Every class this document was rendered with is one the page's
            // own stylesheet selects, so the block cannot be left unstyled
            // by a renamed class on either side.
            let classes: Vec<&str> = main
                .split("class=\"")
                .skip(1)
                .map(|rest| rest.split('"').next().unwrap())
                .collect();
            assert_eq!(
                classes,
                [&format!("markdown-alert-{kind}"), "markdown-alert-title"]
            );
            for class in classes {
                assert!(style.contains(&format!(".{class} {{")), "{class}");
            }
            // The kind's accent is the one its rule names, defined for the
            // light and the dark theme, and print draws a border without it.
            assert!(style.contains(&format!(
                ".markdown-alert-{kind} {{ --alert-accent: var(--alert-{kind}); }}"
            )));
            assert_eq!(style.matches(&format!("--alert-{kind}: #")).count(), 2);
            let print = style.split("@media print").last().unwrap();
            assert!(print.contains(
                "blockquote[class^=\"markdown-alert-\"] { border-left: 4px solid #000; background: none; }"
            ));
            assert!(print.contains(".markdown-alert-title { color: #000; }"));

            let terminal = render(
                &source,
                RenderOptions {
                    color: false,
                    ..RenderOptions::default()
                },
            );
            assert_eq!(
                terminal,
                format!("{BOLD}> {title}{RESET}\n> Body {BOLD}text{RESET}\n\n> - Nested\n")
            );
        }
        // An unknown marker is not an alert: an ordinary quote, text intact.
        let unknown = "> [!FOO]\n> Body\n";
        let (main, _) = rendered(unknown);
        assert_eq!(main, "<blockquote>\n<p>[!FOO]\nBody</p>\n</blockquote>");
        assert_eq!(plain(unknown), "> [!FOO] Body\n");
        // And a document without one has no alert markup at all.
        assert!(!rendered("> Just a quote\n").0.contains("markdown-alert"));
    }

    #[test]
    fn a_bang_stays_attached_to_the_bracket_before_it_at_any_depth() {
        // The parser hands over an unmatched `[` as a text of its own, and
        // the `!` that followed it starts the next. They were written as one
        // word, in a quote or out of one.
        for (source, expected) in [
            ("Wow [!really nice\n", "Wow [!really nice\n"),
            ("- [!NOTE]\n", "- [!NOTE]\n"),
            ("> Wow [!really nice\n", "> Wow [!really nice\n"),
            ("> > Wow [!really nice\n", "> > Wow [!really nice\n"),
            (
                "> - [!NOTE] in a quoted list\n",
                "> - [!NOTE] in a quoted list\n",
            ),
            // A space the author wrote is still a space.
            ("x [ !spaced\n", "x [ !spaced\n"),
        ] {
            assert_eq!(plain(source), expected, "{source:?}");
        }
        // A real alert is recognised where it always was.
        assert_eq!(
            plain("> [!NOTE]\n> Body\n"),
            format!("{BOLD}> Note{RESET}\n> Body\n")
        );
    }

    #[test]
    fn code_free_events_pass_through_without_html_scanning() {
        let markup = "<pre><code class=\"language-diff\">+literal\n</code></pre>";
        assert_eq!(render_html_body(&[Event::Html(markup.into())], &[]), markup);
    }

    #[test]
    fn fenced_blocks_preserve_parser_output_and_containers() {
        for language in ["text", "", "rust"] {
            if cfg!(feature = "highlight") && language == "rust" {
                continue;
            }
            let markdown = format!("```{language} extra\n<&\"'\n\nlast\n```\n");
            let mut expected = String::new();
            html::push_html(
                &mut expected,
                Parser::new_ext(&markdown, markdown_options()),
            );
            assert_eq!(
                RenderedDocument::from_markdown(&MarkdownDocument::new(&markdown)).html(),
                expected,
                "{language}"
            );
        }
        for (markdown, prefix, suffix) in [
            ("~~~diff\n+x\n~~~", "", ""),
            ("```patch\n+x\n", "", ""),
            (
                "> ```diff\n> +x\n> ```",
                "<blockquote>\n",
                "</blockquote>\n",
            ),
            ("- ```diff\n  +x\n  ```", "<ul>\n<li>\n", "</li>\n</ul>\n"),
        ] {
            assert_eq!(RenderedDocument::from_markdown(&MarkdownDocument::new(markdown)).html(), format!("{prefix}<pre class=\"diff\"><code class=\"language-{}\"><span class=\"diff-line diff-addition\">+x\n</span></code></pre>\n{suffix}", if markdown.contains("patch") { "patch" } else { "diff" }));
        }
        assert!(render_html("```diff\n+café\n```").contains("+caf&#233;"));
    }

    #[test]
    fn diff_language_aliases_render_exact_rows() {
        for language in [
            "diff", "patch", "udiff", "Diff", "DIFF", "Patch", "pAtCh", "UDIFF",
        ] {
            let markdown = format!("```{language} extra\ndiff --git a/x b/x\nindex abc..def\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n context\n-old();\n+new(<value>);\n\n```");
            let document = RenderedDocument::from_markdown(&MarkdownDocument::new(markdown));
            assert_eq!(
                document.html(),
                format!(
                    concat!(
                        "<pre class=\"diff\"><code class=\"language-{}\">",
                        "<span class=\"diff-line diff-header\">diff --git a/x b/x\n</span>",
                        "<span class=\"diff-line diff-header\">index abc..def\n</span>",
                        "<span class=\"diff-line diff-header\">--- a/x\n</span>",
                        "<span class=\"diff-line diff-header\">+++ b/x\n</span>",
                        "<span class=\"diff-line diff-hunk\">@@ -1 +1 @@\n</span>",
                        " context\n",
                        "<span class=\"diff-line diff-deletion\">-old();\n</span>",
                        "<span class=\"diff-line diff-addition\">+new(&lt;value&gt;);\n</span>",
                        "\n</code></pre>\n"
                    ),
                    language
                ),
                "{language}"
            );
        }
    }

    #[test]
    fn non_diff_labels_round_trip_without_highlighting() {
        for language in ["diffx", "xdiff", "dIfFx", "xDIFF", "dff", "DFF", "DfF", ""] {
            let markdown = format!("```{language}\n+x\n```");
            let mut expected = String::new();
            html::push_html(
                &mut expected,
                Parser::new_ext(&markdown, markdown_options()),
            );
            assert_eq!(
                RenderedDocument::from_markdown(&MarkdownDocument::new(markdown)).html(),
                expected,
                "{language}"
            );
        }
    }

    #[test]
    fn diff_classifier_covers_preambles_and_body_rows() {
        use DiffLine::{Addition, Context, Deletion, Header, Hunk};
        for (code, expected) in [
            ("@@ wrong counts\n--- drop old comment\n context\n+++ y\nindex += 1\ndiff = a - b\n\\ No newline at end of file\n",
                vec![Hunk, Deletion, Context, Addition, Context, Context, Context]),
            ("diff --git a/x b/y\nnew file mode 100644\ndeleted file mode 100644\nold mode 100644\nnew mode 100755\nsimilarity index 80%\nrename from x\nrename to y\ncopy from x\ncopy to y\nindex abc..def\n--- a/x\n+++ b/y\n@@\n+x\n",
                vec![Header, Header, Header, Header, Header, Header, Header, Header, Header, Header, Header, Header, Header, Hunk, Addition]),
            ("From abc Mon Sep 17\nSubject: example\n---\n x | 2 +-\n 1 file changed\ndiff --git a/x b/x\n--- a/x\n+++ b/x\n@@\n-x\n+y\n-- \n2.50\n",
                vec![Context, Context, Context, Context, Context, Header, Header, Header, Hunk, Deletion, Addition, Context, Context]),
            ("-snippet\n+snippet\ndiff -u a/x b/x\n--- a/x\n+++ b/x\ndiff --cc x\nindex abc..def\n@@ wrong\n-old\n+new\nIndex: next\n===\n--- old\n+++ new\n@@\n+last\n",
                vec![Deletion, Addition, Header, Header, Header, Header, Header, Hunk, Deletion, Addition, Header, Header, Header, Header, Hunk, Addition]),
            ("--- old\n+++ new\nmetadata\n", vec![Header, Header, Header]),
            ("\n+added\n-removed\n context\nlast", vec![Context, Addition, Deletion, Context, Context]),
            ("", vec![]),
        ] {
            let classified: Vec<_> = classify_diff_lines(code).collect();
            assert_eq!(classified.iter().map(|(kind, _)| *kind).collect::<Vec<_>>(), expected, "{code}");
            assert_eq!(classified.iter().map(|(_, line)| *line).collect::<String>(), code);
        }
    }

    #[test]
    fn diff_rows_include_newlines_and_leave_context_bare() {
        let document = RenderedDocument::from_markdown(&MarkdownDocument::new(
            "```diff\n context\n\n-<&\"'\n+new\n+last",
        ));
        assert_eq!(
            document.html(),
            concat!(
                "<pre class=\"diff\"><code class=\"language-diff\"> context\n\n",
                "<span class=\"diff-line diff-deletion\">-&lt;&amp;&quot;&#39;\n</span>",
                "<span class=\"diff-line diff-addition\">+new\n</span>",
                "<span class=\"diff-line diff-addition\">+last</span></code></pre>\n"
            )
        );
    }

    #[cfg(not(feature = "highlight"))]
    #[test]
    fn rust_fences_are_plain_without_highlight() {
        let html = render_html("```rust\nfn main() {}\n```");
        assert!(html.contains("<pre><code class=\"language-rust\">fn main() {}\n</code></pre>"));
        assert!(!html.contains("<span class=\"syntax-"));
    }

    #[cfg(feature = "highlight")]
    #[test]
    fn html_renderer_highlights_rust_code_when_enabled() {
        let html = render_html("```rust\nfn main() {\n    // hi\n    let ready = true;\n}\n```");

        assert!(html.contains(r#"<span class="syntax-keyword">fn</span> main()"#));
        assert!(html.contains(r#"<span class="syntax-comment">// hi</span>"#));
        assert!(html.contains(r#"<span class="syntax-keyword">let</span> ready"#));
        assert!(html.contains(r#"<span class="syntax-keyword">true</span>"#));
    }

    #[test]
    fn renderer_trait_allows_frontend_swap() {
        fn render_with<R: FrontendRenderer<Output = String>>(
            renderer: R,
            document: &MarkdownDocument,
        ) -> String {
            renderer.render_document(document)
        }

        let document = MarkdownDocument::new("A [link](https://example.com).");
        let terminal = render_with(
            TerminalRenderer::new(RenderOptions {
                color: false,
                width: 80,
            }),
            &document,
        );
        let html = render_with(HtmlRenderer, &document);

        assert!(terminal.contains("link (https://example.com)."));
        assert!(html.contains(r#"<a href="https://example.com">link</a>"#));
    }

    #[test]
    fn rendered_document_model_exposes_shared_frontend_output() {
        let document = MarkdownDocument::with_title("# Intro\n\n## Details", "Guide");
        let rendered = RenderedDocument::from_markdown(&document);

        assert_eq!(rendered.title(), "Guide");
        assert!(rendered.html().contains(r#"<h1 id="intro">Intro</h1>"#));
        assert_eq!(
            rendered.headings(),
            &[
                HeadingView {
                    level: 1,
                    title: "Intro".to_owned(),
                    id: "intro".to_owned(),
                },
                HeadingView {
                    level: 2,
                    title: "Details".to_owned(),
                    id: "details".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn app_model_opens_tabs_and_tracks_active_tab() {
        let mut model = AppModel::new();
        let first = model.open_file(PathBuf::from("first.md"), "# First".to_owned());
        let second = model.open_file(PathBuf::from("second.md"), "# Second".to_owned());

        assert_eq!(model.tabs().len(), 2);
        assert_eq!(model.active_tab_id(), Some(second));

        assert!(model.select(first));
        assert_eq!(model.active_tab().map(DocumentTab::title), Some("first.md"));
    }

    #[test]
    fn app_model_closes_inactive_tab_without_changing_active_tab() {
        let mut model = AppModel::new();
        let first = model.open_file(PathBuf::from("first.md"), "# First".to_owned());
        let second = model.open_file(PathBuf::from("second.md"), "# Second".to_owned());

        assert!(model.close(first));

        assert_eq!(model.tabs().len(), 1);
        assert_eq!(model.active_tab_id(), Some(second));
        assert_eq!(
            model.active_tab().map(DocumentTab::title),
            Some("second.md")
        );
    }

    #[test]
    fn app_model_closes_active_tab_and_selects_neighbor() {
        let mut model = AppModel::new();
        let first = model.open_file(PathBuf::from("first.md"), "# First".to_owned());
        let second = model.open_file(PathBuf::from("second.md"), "# Second".to_owned());
        let third = model.open_file(PathBuf::from("third.md"), "# Third".to_owned());

        assert!(model.select(second));
        assert!(model.close(second));

        assert_eq!(model.active_tab_id(), Some(third));
        assert_eq!(
            model.tabs().iter().map(DocumentTab::id).collect::<Vec<_>>(),
            vec![first, third]
        );
    }

    #[test]
    fn app_model_closes_others_and_activates_target() {
        let mut model = AppModel::new();
        model.open_file(PathBuf::from("first.md"), "# First".to_owned());
        let second = model.open_file(PathBuf::from("second.md"), "# Second".to_owned());
        model.open_file(PathBuf::from("third.md"), "# Third".to_owned());

        assert!(model.close_others(second));

        assert_eq!(
            model.tabs().iter().map(DocumentTab::id).collect::<Vec<_>>(),
            vec![second]
        );
        assert_eq!(model.active_tab_id(), Some(second));
    }

    #[test]
    fn app_model_closes_to_left() {
        let mut model = AppModel::new();
        model.open_file(PathBuf::from("first.md"), "# First".to_owned());
        model.open_file(PathBuf::from("second.md"), "# Second".to_owned());
        let third = model.open_file(PathBuf::from("third.md"), "# Third".to_owned());
        let fourth = model.open_file(PathBuf::from("fourth.md"), "# Fourth".to_owned());

        assert!(model.close_to_left(third));

        assert_eq!(
            model.tabs().iter().map(DocumentTab::id).collect::<Vec<_>>(),
            vec![third, fourth]
        );
    }

    #[test]
    fn app_model_closes_to_right() {
        let mut model = AppModel::new();
        let first = model.open_file(PathBuf::from("first.md"), "# First".to_owned());
        model.open_file(PathBuf::from("second.md"), "# Second".to_owned());
        model.open_file(PathBuf::from("third.md"), "# Third".to_owned());

        assert!(model.close_to_right(first));

        assert_eq!(
            model.tabs().iter().map(DocumentTab::id).collect::<Vec<_>>(),
            vec![first]
        );
    }

    #[test]
    fn app_model_refreshes_specific_tab_without_changing_active() {
        let mut model = AppModel::new();
        let first = model.open_file(PathBuf::from("first.md"), "# Old".to_owned());
        let second = model.open_file(PathBuf::from("second.md"), "# Second".to_owned());
        assert!(model.select(second));

        let refreshed = model
            .refresh(first, |path| {
                assert_eq!(path, Path::new("first.md"));
                Ok::<_, std::convert::Infallible>("# New".to_owned())
            })
            .expect("refresh");

        assert_eq!(refreshed, Some(first));
        assert_eq!(model.active_tab_id(), Some(second));
        assert_eq!(
            model
                .tabs()
                .iter()
                .find(|tab| tab.id() == first)
                .map(|tab| tab.document().source()),
            Some("# New")
        );
    }

    #[test]
    fn app_model_closes_last_tab_to_empty_state() {
        let mut model = AppModel::new();
        let id = model.open_file(PathBuf::from("only.md"), "# Only".to_owned());

        assert!(model.close(id));

        assert!(model.tabs().is_empty());
        assert_eq!(model.active_tab_id(), None);
        assert_eq!(model.active_tab(), None);
    }

    #[test]
    fn app_model_refreshes_active_file_backed_tab() {
        let mut model = AppModel::new();
        let id = model.open_file(PathBuf::from("notes.md"), "# Old".to_owned());

        let refreshed = model
            .refresh_active(|path| {
                assert_eq!(path, Path::new("notes.md"));
                Ok::<_, std::convert::Infallible>("# New".to_owned())
            })
            .expect("refresh");

        assert_eq!(refreshed, Some(id));
        assert_eq!(
            model.active_tab().map(|tab| tab.document().source()),
            Some("# New")
        );
    }

    #[test]
    fn app_model_skips_manual_refresh_for_untitled_tab() {
        let mut model = AppModel::new();
        model.open_untitled("stdin", "# Piped".to_owned());

        let refreshed = model
            .refresh_active(|_| Ok::<_, std::convert::Infallible>("# Changed".to_owned()))
            .expect("refresh");

        assert_eq!(refreshed, None);
        assert_eq!(
            model.active_tab().map(|tab| tab.document().source()),
            Some("# Piped")
        );
    }

    #[test]
    fn app_model_refreshes_all_tabs_for_changed_path() {
        let mut model = AppModel::new();
        let path = PathBuf::from("shared.md");
        let first = model.open_file(path.clone(), "# One".to_owned());
        let second = model.open_file(path.clone(), "# Two".to_owned());

        let refreshed = model
            .refresh_path(&path, |_| {
                Ok::<_, std::convert::Infallible>("# Fresh".to_owned())
            })
            .expect("refresh");

        assert_eq!(refreshed, vec![first, second]);
        assert!(model
            .tabs()
            .iter()
            .all(|tab| tab.document().source() == "# Fresh"));
    }

    #[test]
    fn app_model_refreshes_only_tabs_matching_changed_paths() {
        let mut model = AppModel::new();
        let first = model.open_file(PathBuf::from("/tmp/one.md"), "# One".to_owned());
        model.open_file(PathBuf::from("/tmp/two.md"), "# Two".to_owned());
        model.open_untitled("stdin", "# Piped".to_owned());

        let changed = [Path::new("/tmp/one.md")];
        let refreshed = model
            .refresh_changed_paths(changed, |path| {
                Ok::<_, std::convert::Infallible>(format!("# Fresh {}", path.display()))
            })
            .expect("refresh");

        assert_eq!(refreshed, vec![first]);
        assert_eq!(model.tabs()[0].document().source(), "# Fresh /tmp/one.md");
        assert_eq!(model.tabs()[1].document().source(), "# Two");
        assert_eq!(model.tabs()[2].document().source(), "# Piped");
    }

    #[test]
    fn app_model_marks_changed_paths_stale_until_refreshed() {
        let mut model = AppModel::new();
        let first = model.open_file(PathBuf::from("/tmp/one.md"), "# One".to_owned());
        let second = model.open_file(PathBuf::from("/tmp/two.md"), "# Two".to_owned());

        let stale = model.mark_changed_paths_stale([Path::new("/tmp/one.md")]);

        assert_eq!(stale, vec![first]);
        assert!(model.is_stale(first));
        assert!(!model.is_stale(second));

        model
            .refresh_path(Path::new("/tmp/one.md"), |_| {
                Ok::<_, std::convert::Infallible>("# Fresh".to_owned())
            })
            .expect("refresh");

        assert!(!model.is_stale(first));
    }

    #[test]
    fn app_model_toggles_editing_and_tracks_dirty_state_on_edits() {
        let mut model = AppModel::new();
        let id = model.open_file(PathBuf::from("/tmp/notes.md"), "# Notes".to_owned());

        assert!(!model.tabs()[0].is_editing());
        assert_eq!(model.toggle_editing(id), Some(true));
        assert!(model.tabs()[0].is_editing());
        assert!(!model.tabs()[0].is_dirty());

        assert!(model.update_source(id, "# Edited".to_owned()));
        assert_eq!(model.tabs()[0].document().source(), "# Edited");
        assert!(model.tabs()[0].is_dirty());

        assert!(model.mark_saved(id));
        assert!(!model.tabs()[0].is_dirty());

        assert_eq!(model.toggle_editing(id), Some(false));
        assert!(!model.tabs()[0].is_editing());
    }

    #[test]
    fn app_model_editing_operations_on_missing_tab_return_none_or_false() {
        let mut model = AppModel::new();

        assert_eq!(model.toggle_editing(99), None);
        assert!(!model.update_source(99, "# Nope".to_owned()));
        assert!(!model.mark_saved(99));
        assert!(!model.assign_path(99, PathBuf::from("/tmp/nope.md")));
    }

    #[test]
    fn app_model_assigns_path_and_title_for_untitled_tab() {
        let mut model = AppModel::new();
        let id = model.open_untitled("stdin", "# Draft".to_owned());

        assert!(model.tabs()[0].path().is_none());

        assert!(model.assign_path(id, PathBuf::from("/tmp/draft.md")));

        assert_eq!(model.tabs()[0].path(), Some(Path::new("/tmp/draft.md")));
        assert_eq!(model.tabs()[0].title(), "draft.md");
        assert_eq!(model.tabs()[0].document().source(), "# Draft");
    }

    #[test]
    fn app_model_refresh_tab_leaves_dirty_edits_unchanged() {
        let mut model = AppModel::new();
        let id = model.open_file(PathBuf::from("/tmp/notes.md"), "# Old".to_owned());
        model.toggle_editing(id);
        model.update_source(id, "# Unsaved".to_owned());

        let refreshed = model
            .refresh(id, |_| {
                Ok::<_, std::convert::Infallible>("# Fresh".to_owned())
            })
            .expect("refresh");

        assert_eq!(refreshed, None);
        assert_eq!(model.tabs()[0].document().source(), "# Unsaved");
        assert!(model.tabs()[0].is_editing());
        assert!(model.tabs()[0].is_dirty());
    }

    #[test]
    fn app_model_force_refresh_discards_dirty_edits_after_confirmation() {
        let mut model = AppModel::new();
        let id = model.open_file(PathBuf::from("/tmp/notes.md"), "# Old".to_owned());
        model.toggle_editing(id);
        model.update_source(id, "# Unsaved".to_owned());

        let refreshed = model
            .force_refresh(id, |_| {
                Ok::<_, std::convert::Infallible>("# Fresh".to_owned())
            })
            .expect("refresh");

        assert_eq!(refreshed, Some(id));
        assert_eq!(model.tabs()[0].document().source(), "# Fresh");
        assert!(!model.tabs()[0].is_editing());
        assert!(!model.tabs()[0].is_dirty());
    }

    #[test]
    fn app_model_refresh_changed_paths_preserves_dirty_tabs_as_stale() {
        let mut model = AppModel::new();
        let dirty_id = model.open_file(PathBuf::from("/tmp/one.md"), "# One".to_owned());
        let clean_id = model.open_file(PathBuf::from("/tmp/two.md"), "# Two".to_owned());
        model.toggle_editing(dirty_id);
        model.update_source(dirty_id, "# One edited".to_owned());

        let changed = [Path::new("/tmp/one.md"), Path::new("/tmp/two.md")];
        let refreshed = model
            .refresh_changed_paths(changed, |path| {
                Ok::<_, std::convert::Infallible>(format!("# Fresh {}", path.display()))
            })
            .expect("refresh");

        assert_eq!(refreshed, vec![clean_id]);
        assert!(model.is_stale(dirty_id));
        assert_eq!(model.tabs()[0].document().source(), "# One edited");
        assert_eq!(model.tabs()[1].document().source(), "# Fresh /tmp/two.md");
    }

    #[test]
    fn app_model_refresh_changed_paths_refreshes_clean_tabs_still_in_edit_mode() {
        let mut model = AppModel::new();
        let id = model.open_file(PathBuf::from("/tmp/notes.md"), "# One".to_owned());
        model.toggle_editing(id);
        model.update_source(id, "# Saved".to_owned());
        model.mark_saved(id);

        let refreshed = model
            .refresh_changed_paths([Path::new("/tmp/notes.md")], |_| {
                Ok::<_, std::convert::Infallible>("# Saved".to_owned())
            })
            .expect("refresh");

        assert_eq!(refreshed, vec![id]);
        assert!(!model.is_stale(id));
        assert_eq!(model.tabs()[0].document().source(), "# Saved");
    }

    #[test]
    fn app_model_refreshes_all_file_backed_tabs_for_directory_events() {
        let mut model = AppModel::new();
        let first = model.open_file(PathBuf::from("README.md"), "# Old readme".to_owned());
        let second = model.open_file(PathBuf::from("docs/guide.md"), "# Old guide".to_owned());
        model.open_untitled("stdin", "# Piped".to_owned());

        let refreshed = model
            .refresh_file_backed(|path| {
                Ok::<_, std::convert::Infallible>(format!("# Fresh {}", path.display()))
            })
            .expect("refresh");

        assert_eq!(refreshed, vec![first, second]);
        assert_eq!(model.tabs()[0].document().source(), "# Fresh README.md");
        assert_eq!(model.tabs()[1].document().source(), "# Fresh docs/guide.md");
        assert_eq!(model.tabs()[2].document().source(), "# Piped");
    }

    #[test]
    fn app_model_reports_unique_watched_directories() {
        let mut model = AppModel::new();
        model.open_file(PathBuf::from("README.md"), String::new());
        model.open_file(PathBuf::from("docs/guide.md"), String::new());
        model.open_file(PathBuf::from("docs/notes.md"), String::new());

        assert_eq!(
            model.watched_directories(),
            vec![PathBuf::from("."), PathBuf::from("docs")]
        );
    }

    #[test]
    fn app_model_reports_tab_ids_affected_by_bulk_close_actions() {
        let mut model = AppModel::new();
        let first = model.open_untitled("one", "# One".to_owned());
        let second = model.open_untitled("two", "# Two".to_owned());
        let third = model.open_untitled("three", "# Three".to_owned());

        assert_eq!(model.other_tab_ids(second), vec![first, third]);
        assert_eq!(model.tab_ids_to_left(second), vec![first]);
        assert_eq!(model.tab_ids_to_right(second), vec![third]);
        assert!(model.other_tab_ids(99).is_empty());
        assert!(model.tab_ids_to_left(99).is_empty());
        assert!(model.tab_ids_to_right(99).is_empty());
    }

    #[test]
    fn app_model_drops_watched_directory_after_last_tab_in_directory_closes() {
        let mut model = AppModel::new();
        let readme = model.open_file(PathBuf::from("README.md"), String::new());
        let guide = model.open_file(PathBuf::from("docs/guide.md"), String::new());

        assert!(model.close(guide));

        assert_eq!(model.watched_directories(), vec![PathBuf::from(".")]);
        assert!(model.close(readme));
        assert!(model.watched_directories().is_empty());
    }

    #[test]
    fn app_view_contains_tabs_and_active_html() {
        let mut model = AppModel::new();
        let id = model.open_file(
            PathBuf::from("notes.md"),
            "# Notes\n\n## Details".to_owned(),
        );
        let view = app_view(&model);

        assert_eq!(view.active_tab_id, Some(id));
        assert_eq!(view.tabs[0].title, "notes.md");
        assert!(view.active_html.contains(r#"<h1 id="notes">Notes</h1>"#));
        assert_eq!(
            view.headings,
            vec![
                HeadingView {
                    level: 1,
                    title: "Notes".to_owned(),
                    id: "notes".to_owned(),
                },
                HeadingView {
                    level: 2,
                    title: "Details".to_owned(),
                    id: "details".to_owned(),
                }
            ]
        );
        assert!(!view.tabs[0].stale);
        assert!(!view.tabs[0].editing);
        assert!(!view.tabs[0].dirty);
        assert_eq!(view.active_source, "# Notes\n\n## Details");
        assert_eq!(view.preferences, GuiPreferences::default());
    }

    #[test]
    fn app_view_reflects_editing_and_dirty_tab_state_without_rendering_markdown() {
        let mut model = AppModel::new();
        let id = model.open_file(PathBuf::from("/tmp/notes.md"), "# Notes".to_owned());
        model.toggle_editing(id);
        model.update_source(id, "# Edited notes".to_owned());

        let view = app_view(&model);

        assert!(view.tabs[0].editing);
        assert!(view.tabs[0].dirty);
        assert_eq!(view.active_source, "# Edited notes");
        assert!(view.headings.is_empty());
        assert!(!view.active_html.contains("Edited notes"));
    }

    #[test]
    fn app_view_generates_unique_heading_ids() {
        let mut model = AppModel::new();
        model.open_file(
            PathBuf::from("notes.md"),
            "# Intro!\n\n## Intro\n\n### Intro".to_owned(),
        );
        let view = app_view(&model);

        assert_eq!(
            view.headings
                .iter()
                .map(|heading| heading.id.as_str())
                .collect::<Vec<_>>(),
            vec!["intro", "intro-2", "intro-3"]
        );
    }

    #[test]
    fn app_view_empty_state_has_open_affordance() {
        let model = AppModel::new();
        let view = app_view(&model);

        assert!(view.active_html.contains("No document open"));
        assert!(view.active_html.contains("data-action=\"open\""));
        assert!(view.active_html.contains(".md, .markdown, and .mdown"));
    }

    #[test]
    fn app_view_includes_preferences_and_stale_tabs() {
        let mut model = AppModel::new();
        let id = model.open_file(PathBuf::from("/tmp/readme.md"), "# Readme".to_owned());
        model.mark_changed_paths_stale([Path::new("/tmp/readme.md")]);

        let view = app_view_with_preferences(
            &model,
            GuiPreferences {
                theme: ThemePreference::Dark,
                sidebar_visible: false,
                auto_refresh: false,
                ..GuiPreferences::default()
            },
        );

        assert_eq!(view.active_tab_id, Some(id));
        assert!(view.tabs[0].stale);
        assert_eq!(view.preferences.theme, ThemePreference::Dark);
        assert!(!view.preferences.sidebar_visible);
        assert!(!view.preferences.auto_refresh);
    }

    #[test]
    fn gui_preferences_round_trip() {
        let mut preferences = GuiPreferences {
            theme: ThemePreference::Dark,
            sidebar_visible: false,
            auto_refresh: false,
            single_key_shortcuts: false,
            window_width: 1200,
            window_height: 840,
            ..GuiPreferences::default()
        };
        preferences.record_open_files(
            [
                PathBuf::from("/tmp/readme.md"),
                PathBuf::from("/tmp/guide.md"),
            ],
            Some(Path::new("/tmp/guide.md")),
        );

        let parsed = GuiPreferences::parse(&preferences.serialize());

        assert_eq!(parsed, preferences);
    }

    #[test]
    fn gui_preferences_ignore_invalid_values() {
        let preferences = GuiPreferences::parse(
            "theme=neon\nsidebar_visible=maybe\nauto_refresh=false\nwindow_width=2\nwindow_height=900\n",
        );

        assert_eq!(preferences.theme, ThemePreference::System);
        assert!(preferences.sidebar_visible);
        assert!(!preferences.auto_refresh);
        assert_eq!(preferences.window_width, 980);
        assert_eq!(preferences.window_height, 900);
    }
}
