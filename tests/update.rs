//! Only the owner's own programs may replace this one, and a failed attempt must leave it as it was.
//! The keys here are made up on the spot and thrown away.
use minisign::{sign, KeyAlgorithm, KeyPair};
use owl::update::*;
use std::{fs, io::Cursor};

struct Owner { pair: KeyPair, key: String }
fn owner_with(kind: KeyAlgorithm) -> Owner { let pair = KeyPair::generate_unencrypted_keypair(kind).unwrap(); let key = pair.pk.to_box().unwrap().to_string(); Owner { pair, key } }
fn owner() -> Owner { owner_with(KeyAlgorithm::Ed25519) }
impl Owner { fn sign(&self, data: &[u8], says: &str) -> String { sign(Some(&self.pair.pk), &self.pair.sk, Cursor::new(data), Some(says), None).unwrap().to_string() } }
const V: Version = Version(1, 6, 0);

#[test]
fn versions() {
    assert_eq!(Version::parse("1.6.0"), Some(V)); assert!(Version(1, 10, 0) > V && Version(1, 5, 9) < V && Version(2, 0, 0) > Version(1, 99, 99));
    for bad in ["", "1.6", "1.6.0.1", "v1.6.0", "1.6.0-beta", "1..0", "1.6.x", " 1.6.0", "1.6.0/../..", "123456.0.0", "+1.0.0", "1.6.0\n"] { assert_eq!(Version::parse(bad), None, "{bad:?}"); }
}
#[test]
fn takes_only_the_owners_programs() {
    let (me, other) = (owner(), owner()); let program = b"MZ pretend program".to_vec(); let sig = me.sign(&program, "owl-cursor 1.6.0");
    assert!(genuine(&program, &sig, &me.key, V));
    let mut bent = program.clone(); bent[5] ^= 1; assert!(!genuine(&bent, &sig, &me.key, V), "a changed program");
    assert!(!genuine(&program[..program.len() - 1], &sig, &me.key, V), "a cut-off download"); assert!(!genuine(b"", &sig, &me.key, V), "an empty download");
    assert!(!genuine(&program, &other.sign(&program, "owl-cursor 1.6.0"), &me.key, V), "somebody else's signature");
    assert!(!genuine(&program, &sig, &me.key, Version(1, 7, 0)), "an old program passed off as a new one");
    assert!(!genuine(&program, &sig.replace("owl-cursor 1.6.0", "owl-cursor 1.7.0"), &me.key, Version(1, 7, 0)), "a changed version in the signature");
    for junk in ["", "hello", "untrusted comment: x\nAAAA\ntrusted comment: owl-cursor 1.6.0\nAAAA"] { assert!(!genuine(&program, junk, &me.key, V)); }
    for none in ["", "untrusted comment: nothing yet\n", "not a key"] { assert!(!genuine(&program, &sig, none, V) && !has_key(none), "no key means no updates"); }
}
/// minisign makes keys of a newer kind by default since version 2. Those must work too.
#[test]
fn takes_both_kinds_of_keys() {
    for kind in [KeyAlgorithm::Ed25519, KeyAlgorithm::SlhDsa] { let me = owner_with(kind); let sig = me.sign(b"MZ", "owl-cursor 1.6.0"); assert!(has_key(&me.key) && genuine(b"MZ", &sig, &me.key, V) && !genuine(b"MX", &sig, &me.key, V), "{kind}"); }
}
#[test]
fn believes_only_a_signed_note() {
    let (me, other) = (owner(), owner()); let note = b"owl-cursor 1.6.0\n"; let sig = me.sign(note, "the newest version");
    assert_eq!(newest(note, &sig, &me.key), Some(V)); assert_eq!(newest(b"owl-cursor 9.9.9\n", &sig, &me.key), None); assert_eq!(newest(note, &other.sign(note, "x"), &me.key), None);
    let odd = b"owl-cursor 1.6.0 and more"; assert_eq!(newest(odd, &me.sign(odd, "x"), &me.key), None);
}
#[test]
fn replaces_safely() {
    let d = std::env::temp_dir().join(format!("owl-update-{}", std::process::id())); fs::create_dir_all(&d).unwrap(); let exe = d.join("owl cursor.exe"); let names = || { let mut v: Vec<_> = fs::read_dir(&d).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect(); v.sort(); v };
    fs::write(&exe, "old").unwrap(); replace(&exe, b"new").unwrap(); assert_eq!(fs::read(&exe).unwrap(), b"new"); assert_eq!(names(), ["owl cursor.exe", "owl cursor.exe.old"]);
    undo(&exe); assert_eq!(fs::read(&exe).unwrap(), b"old"); assert_eq!(names(), ["owl cursor.exe"]);
    // Something in the way of the new file: nothing may change.
    fs::create_dir(d.join("owl cursor.exe.new")).unwrap(); assert!(replace(&exe, b"new").is_err()); assert_eq!(fs::read(&exe).unwrap(), b"old"); fs::remove_dir(d.join("owl cursor.exe.new")).unwrap();
    // The old one cannot be moved aside: the same.
    fs::create_dir_all(d.join("owl cursor.exe.old/x")).unwrap(); assert!(replace(&exe, b"new").is_err()); assert_eq!(fs::read(&exe).unwrap(), b"old"); assert_eq!(names(), ["owl cursor.exe", "owl cursor.exe.old"]); fs::remove_dir_all(d.join("owl cursor.exe.old")).unwrap();
    // Left over from a crash.
    fs::write(d.join("owl cursor.exe.new"), "half").unwrap(); replace(&exe, b"newer").unwrap(); assert_eq!(fs::read(&exe).unwrap(), b"newer"); assert!(tidy(&exe)); assert_eq!(names(), ["owl cursor.exe"]);
    fs::remove_dir_all(&d).unwrap();
}
