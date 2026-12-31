//! Signs a release, on GitHub: cargo run --release --example sign -- <version> <program>
//!
//! The owner's private key and its password come from MINISIGN_SECRET_KEY and MINISIGN_PASSWORD, and go nowhere else.
//! It writes the signature of the program, the note that names the newest version, and the signature of that. Then it
//! checks them the way the owl will, so that a release that no owl would accept never gets out.
use minisign::{sign, PublicKey, SecretKeyBox};
use owl::update::*;
use std::{env::var, fs, io::Cursor, path::Path};
fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect(); let [version, program] = &args[..] else { return Err("say which version and which program".into()) };
    let v = Version::parse(version).ok_or("that is not a version")?; if v != Version::current() { return Err(format!("this is version {}, not {v}", Version::current())); }
    if !has_key(KEY) { return Err("assets/update-key.pub holds no key yet. See docs/signing-key.md".into()); }
    let secret = var("MINISIGN_SECRET_KEY").ok().filter(|s| !s.trim().is_empty()).ok_or("the secret MINISIGN_SECRET_KEY is missing. See docs/signing-key.md")?;
    let key = SecretKeyBox::from_string(secret.replace('\r', "").trim()).and_then(|k| k.into_secret_key(Some(var("MINISIGN_PASSWORD").unwrap_or_default()))).map_err(|_| "the key or its password is not right")?;
    let public = PublicKey::from_secret_key(&key).map_err(|_| "that key cannot sign")?;
    let write = |file: &Path, data: &[u8], says: &str| -> Result<String, String> { let s = sign(Some(&public), &key, Cursor::new(data), Some(says), None).map_err(|_| "signing failed")?.to_string(); let mut n = file.as_os_str().to_owned(); n.push(".minisig"); fs::write(n, &s).map_err(|e| e.to_string())?; Ok(s) };
    let program = Path::new(program); let data = fs::read(program).map_err(|e| e.to_string())?; let note = format!("owl-cursor {v}\n"); let latest = program.with_file_name("latest.txt"); fs::write(&latest, &note).map_err(|e| e.to_string())?;
    let (a, b) = (write(program, &data, &format!("owl-cursor {v}"))?, write(&latest, note.as_bytes(), "the newest version")?);
    if !genuine(&data, &a, KEY, v) || newest(note.as_bytes(), &b, KEY) != Some(v) { return Err("the secret key does not belong to the public key in assets/update-key.pub".into()); }
    println!("signed version {v}, and the owl accepts it"); Ok(())
}
