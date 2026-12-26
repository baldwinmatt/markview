//! Reviewer identity for a server behind an authenticating proxy.
//!
//! markview never signs anyone in. It believes the header named by
//! `--trust-user-header`, which is only safe behind a proxy that overwrites
//! it. A request without the header is the owner only if it carries the
//! cookie that the one-time owner link hands out.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Write as _};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use hmac::{Hmac, Mac};
use markview::annotations::{self, Actor, Role, OWNER_ID};
use markview::IdentityOptions;
use sha2::Sha256;

use super::serve_annotations::{token_matches, INTERPRETED_HEADERS};

/// Carries the owner link's key from `--daemon` to the process it starts.
pub const LINK_KEY_ENV: &str = "MARKVIEW_OWNER_KEY";
const NAME_CAP: usize = 64;

pub struct Identity {
    /// Lowercase, as request headers are compared.
    header: String,
    owner_email: Option<String>,
    owner_name: String,
    default_role: Role,
    /// Reviewers given a role by name, by lowercase email.
    named: HashMap<String, Role>,
    /// Keys the hash that stands for an email in a comment file.
    hash_key: Vec<u8>,
    link_key: String,
    link_used: AtomicBool,
    cookie_secret: String,
}

impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Identity")
            .field("header", &self.header)
            .finish_non_exhaustive()
    }
}

/// One server holds one identity, shared by every rescanned config.
impl PartialEq for Identity {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for Identity {}

fn invalid(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

/// A header markview or HTTP itself gives a meaning to cannot name a user.
fn reserved_header(name: &str) -> bool {
    INTERPRETED_HEADERS.contains(&name)
        || name == "cookie"
        || name.starts_with("content-")
        || name.starts_with("x-markview-")
}

/// The part of an email before `@`, limited to characters that cannot forge
/// anything in a comment listing.
fn display_name(email: &str) -> String {
    let name: String = email
        .split('@')
        .next()
        .unwrap_or("")
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || "._+-".contains(*ch))
        .take(NAME_CAP)
        .collect();
    if name.is_empty() {
        "reviewer".to_owned()
    } else {
        name
    }
}

/// The header's value as an email, or `None` if it is not one address.
fn email(value: &str) -> Option<String> {
    let plausible = value.len() <= 254
        && value.split('@').count() == 2
        && !value.starts_with('@')
        && !value.ends_with('@')
        && !value
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control() || ch == ',');
    plausible.then(|| value.to_lowercase())
}

/// The roles given by name. An email listed twice gets the higher role.
fn named_roles(options: &IdentityOptions) -> io::Result<HashMap<String, Role>> {
    let commenters = options
        .commenters
        .iter()
        .map(|value| ("--commenter", value, Role::Commenter));
    let approvers = options
        .approvers
        .iter()
        .map(|value| ("--approver", value, Role::Approver));
    commenters
        .chain(approvers)
        .map(|(flag, value, role)| {
            email(value)
                .map(|email| (email, role))
                .ok_or_else(|| invalid(format!("{flag}: {value:?} is not an email address")))
        })
        .collect()
}

fn user_config_directory() -> io::Result<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .map(|config| config.join("markview"))
        .ok_or_else(|| invalid("set HOME or XDG_CONFIG_HOME to use reviewer identity".to_owned()))
}

/// The key lives with the user, never in a repository, so a committed comment
/// file cannot be used to test guesses at a reviewer's email.
fn load_hash_key() -> io::Result<Vec<u8>> {
    let directory = user_config_directory()?;
    fs::create_dir_all(&directory)?;
    let path = directory.join("identity.key");
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    match options.open(&path) {
        Ok(mut file) => file.write_all(annotations::random_hex()?.as_bytes())?,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    let key = fs::read(&path)?;
    if key.len() < 32 {
        return Err(invalid(format!(
            "{} is too short to be a key; delete it to make a new one",
            path.display()
        )));
    }
    Ok(key)
}

impl Identity {
    /// `None` unless a trusted header was named.
    pub fn new(options: &IdentityOptions) -> io::Result<Option<Self>> {
        let Some(header) = options.header.as_deref() else {
            return Ok(None);
        };
        let header = header.to_ascii_lowercase();
        let token = !header.is_empty()
            && header
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte));
        if !token || reserved_header(&header) {
            return Err(invalid(format!(
                "--trust-user-header: {header:?} cannot name a user header"
            )));
        }
        let owner_email = options
            .owner
            .as_deref()
            .map(|value| {
                email(value)
                    .ok_or_else(|| invalid(format!("--owner: {value:?} is not an email address")))
            })
            .transpose()?;
        let default_role = match options.default_role.as_deref() {
            None | Some("viewer") => Role::Viewer,
            Some("commenter") => Role::Commenter,
            Some(other) => {
                return Err(invalid(format!(
                    "--default-role must be viewer or commenter, not {other:?}"
                )))
            }
        };
        let link_key = match std::env::var(LINK_KEY_ENV) {
            Ok(key) if key.len() >= 32 => key,
            _ => annotations::random_hex()?,
        };
        Ok(Some(Self {
            header,
            owner_name: owner_email
                .as_deref()
                .map_or_else(|| OWNER_ID.to_owned(), display_name),
            owner_email,
            default_role,
            named: named_roles(options)?,
            hash_key: load_hash_key()?,
            link_key,
            link_used: AtomicBool::new(false),
            cookie_secret: annotations::random_hex()?,
        }))
    }

    pub fn header(&self) -> &str {
        &self.header
    }

    /// What `--daemon` hands the child, so both print the same link.
    pub fn link_key(&self) -> &str {
        &self.link_key
    }

    pub fn owner_link(&self, port: u16) -> String {
        format!("http://localhost:{port}/?owner={}", self.link_key)
    }

    fn cookie_name(port: u16) -> String {
        // Cookies are shared across ports, so two servers need two names.
        format!("markview_owner_{port}")
    }

    /// Spends the owner link: the `Set-Cookie` value the first time `key` is
    /// presented, and nothing after that.
    pub fn redeem(&self, key: &str, port: u16) -> Option<String> {
        (token_matches(Some(key), &self.link_key) && !self.link_used.swap(true, Ordering::SeqCst))
            .then(|| {
                format!(
                    "{}={}; HttpOnly; SameSite=Strict; Path=/",
                    Self::cookie_name(port),
                    self.cookie_secret
                )
            })
    }

    fn owner(&self) -> Actor {
        Actor {
            name: self.owner_name.clone(),
            id: OWNER_ID.to_owned(),
            role: Role::Owner,
        }
    }

    fn reviewer(&self, email: &str) -> Actor {
        if self.owner_email.as_deref() == Some(email) {
            return self.owner();
        }
        let mut mac =
            Hmac::<Sha256>::new_from_slice(&self.hash_key).expect("HMAC takes a key of any length");
        mac.update(email.as_bytes());
        let id = annotations::hex(&mac.finalize().into_bytes()[..12]);
        Actor {
            name: display_name(email),
            id,
            role: *self.named.get(email).unwrap_or(&self.default_role),
        }
    }

    /// Who sent a request, from its trusted header and `Cookie` header. The
    /// header wins: a proxied request never becomes the owner by cookie.
    pub fn actor(&self, user: Option<&str>, cookies: Option<&str>, port: u16) -> Actor {
        let anonymous = Actor {
            name: String::new(),
            id: String::new(),
            role: Role::Viewer,
        };
        if let Some(user) = user {
            return email(user).map_or(anonymous, |email| self.reviewer(&email));
        }
        let name = Self::cookie_name(port);
        let owns = cookies.is_some_and(|cookies| {
            cookies.split(';').any(|cookie| {
                cookie.trim().split_once('=').is_some_and(|(key, value)| {
                    key == name && token_matches(Some(value), &self.cookie_secret)
                })
            })
        });
        if owns {
            self.owner()
        } else {
            anonymous
        }
    }
}

/// The API's actor: whatever holds the API token is an agent.
pub fn agent() -> Actor {
    Actor {
        name: "agent".to_owned(),
        id: "agent".to_owned(),
        role: Role::Agent,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity() -> Identity {
        Identity {
            header: "x-tunnel-user".to_owned(),
            owner_email: Some("own@example.test".to_owned()),
            owner_name: "own".to_owned(),
            default_role: Role::Commenter,
            named: HashMap::new(),
            hash_key: vec![7; 32],
            link_key: "k".repeat(48),
            link_used: AtomicBool::new(false),
            cookie_secret: "secret".to_owned(),
        }
    }

    #[test]
    fn the_header_decides_who_is_asking() {
        let identity = identity();
        let sam = identity.actor(Some("Sam@Example.test"), None, 1);
        assert_eq!((sam.name.as_str(), sam.role), ("sam", Role::Commenter));
        assert_eq!(sam, identity.actor(Some("sam@example.test"), None, 1));
        assert_ne!(sam.id, identity.actor(Some("sam@other.test"), None, 1).id);
        assert!(!sam.id.contains("sam"));
        assert_eq!(
            identity.actor(Some("own@example.test"), None, 1).role,
            Role::Owner
        );
    }

    #[test]
    fn a_request_without_the_header_needs_the_owner_cookie() {
        let identity = identity();
        assert_eq!(identity.actor(None, None, 1).role, Role::Viewer);
        let cookie = Some("other=1; markview_owner_1=secret");
        assert_eq!(identity.actor(None, cookie, 1).role, Role::Owner);
        assert_eq!(identity.actor(None, cookie, 2).role, Role::Viewer);
        assert_eq!(
            identity.actor(Some("a@b, c@d"), cookie, 1).role,
            Role::Viewer,
            "a header that is not one email must not fall back to the cookie"
        );
    }

    #[test]
    fn a_named_role_replaces_the_default_and_the_higher_one_wins() {
        let options = IdentityOptions {
            commenters: vec!["a@x.test".to_owned(), "b@x.test".to_owned()],
            approvers: vec!["B@X.test".to_owned()],
            ..IdentityOptions::default()
        };
        let identity = Identity {
            default_role: Role::Viewer,
            named: named_roles(&options).unwrap(),
            ..identity()
        };
        let role = |email| identity.actor(Some(email), None, 1).role;
        assert_eq!(role("a@x.test"), Role::Commenter);
        assert_eq!(role("b@x.test"), Role::Approver);
        assert_eq!(role("c@x.test"), Role::Viewer);
    }

    #[test]
    fn the_owner_link_works_once() {
        let identity = identity();
        assert!(identity.redeem("wrong", 1).is_none());
        assert!(identity.redeem(&"k".repeat(48), 1).is_some());
        assert!(identity.redeem(&"k".repeat(48), 1).is_none());
    }

    #[test]
    fn a_name_cannot_forge_listing_text() {
        assert_eq!(display_name("a]`#\n<x@y"), "ax");
        assert_eq!(display_name("@y"), "reviewer");
    }
}
