//! What an update must pass before it is let in.
//! No network and no windows in here, so all of it is tested on any system.
use minisign_verify::{PublicKey, Signature};
use std::fmt;

/// The owner's public key, which is meant to be seen. While the file holds none, nothing counts as an update.
pub const KEY: &str = include_str!("../assets/update-key.pub");

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Version(pub u32, pub u32, pub u32);
impl Version {
    pub fn current() -> Version { Version::parse(env!("CARGO_PKG_VERSION")).expect("a plain version number") }
    /// Three short numbers and nothing else: the text ends up in an address, on the sign and in the settings.
    pub fn parse(s: &str) -> Option<Version> {
        let mut n = s.split('.').map(|p| ((1..=5).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse().ok()).flatten());
        let v = Version(n.next()??, n.next()??, n.next()??); n.next().is_none().then_some(v)
    }
}
impl fmt::Display for Version { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "{}.{}.{}", self.0, self.1, self.2) } }

fn key(text: &str) -> Option<PublicKey> { text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("untrusted comment")).find_map(|l| PublicKey::from_base64(l).ok()) }
pub fn has_key(text: &str) -> bool { key(text).is_some() }
fn signed(data: &[u8], sig: &str, by: &str) -> Option<String> {
    let s = Signature::decode(sig).ok()?; key(by)?.verify(data, &s, false).ok()?; Some(s.trusted_comment().to_string())
}
/// The note on the releases page that says which version is the newest: one line, "owl-cursor 1.6.0".
pub fn newest(note: &[u8], sig: &str, by: &str) -> Option<Version> {
    signed(note, sig, by)?; Version::parse(std::str::from_utf8(note).ok()?.trim_end().strip_prefix("owl-cursor ")?)
}
/// Is this the program of that very version, signed by the owner? The version is part of what is signed, so that an
/// old program cannot be passed off as a new one.
pub fn genuine(program: &[u8], sig: &str, by: &str, v: Version) -> bool { signed(program, sig, by).is_some_and(|c| c == format!("owl-cursor {v}")) }

