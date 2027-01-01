//! Choices from the tray menu and the settings window, kept in %APPDATA%\OwlCursor\settings.txt, and the optional autostart entry.
use super::{dev, lang::CHOICES};
use owl::{update::Version, Theme};
use std::path::{Path, PathBuf};
use windows_sys::Win32::System::Registry::*;

pub const SIZES: [(&str, f32); 4] = [("Small", 0.55), ("Medium", 0.74), ("Large", 1.0), ("Huge", 1.5)];
/// How bad the free owl may be: how `mischief=` has it in the file.
pub use owl::mischief::LEVELS;
pub const THEMES: [(&str, Theme); 3] = [("Midnight", Theme::Midnight), ("Tawny", Theme::Tawny), ("Snowy", Theme::Snowy)];

/// The most room it can be told to leave.
pub const FARTHEST: u16 = 160;

/// `keys` holds the shortcuts for pausing, for a trick, for calling the free owl and for sending it to bed, as the Windows shortcut box gives them: the key, plus Ctrl, Alt and Shift in the upper half.
pub struct Settings { pub theme: usize, pub scale: f32, pub hide_arrow: bool, pub yarn: bool, /** It lives on the desktop instead of following the arrow. */ pub free: bool, /** And how bad it may be there, see LEVELS. */ pub mischief: usize, /** How much room to leave around the arrow, in pixels of an ordinary screen, and on which side of it to stand, in degrees clockwise from the top. */ pub distance: u16, pub side: u16, /** No side in particular: it only keeps its distance. */ pub loose: bool, pub greeted: bool, pub lang: usize, pub fast: bool, pub smooth: bool, pub card: bool, pub keys: [u16; 4],
    /// When the updater last had an answer (seconds since 1970), what it found, and which version's sign has stood.
    pub check_updates: bool, pub update_checked: u64, pub update_found: Option<Version>, pub update_shown: Option<Version>, pub update_letter: u64,
    /** Has the choice between installing and just running been made, and has the sign "I live here!" stood? */ pub settled: bool, pub shown_home: bool,
    pub holidays: bool, /** The settings as ordinary Windows controls, for a PC whose web view makes trouble. Only in the file. */ pub plain: bool, /** The last year whose beginning was celebrated. */ pub celebrated: u32,
    /** Not in the file, see `dev`. */ pub kept: Option<Kept>, pub kept_year: Option<u32> }
/// What dev mode plays with. The file goes on saying what was true before.
#[derive(Clone, Copy)]
pub struct Kept { settled: bool, shown_home: bool, update_checked: u64, update_found: Option<Version>, update_shown: Option<Version>, update_letter: u64 }
const KEYS: [&str; 4] = ["pause_shortcut", "trick_shortcut", "call_shortcut", "bed_shortcut"];
/// Ctrl+Alt+B, until somebody picks another one.
const BED: u16 = 0x642;
fn path() -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("APPDATA")?).join("OwlCursor").join("settings.txt")) }
impl Settings {
    pub fn load() -> Settings {
        let mut s = Settings { theme: 0, scale: SIZES[1].1, hide_arrow: false, yarn: false, free: false, mischief: 0, distance: 0, side: 315, loose: false, greeted: false, lang: 0, fast: false, smooth: false, card: false, keys: [0, 0, 0, BED], check_updates: true, update_checked: 0, update_found: None, update_shown: None, update_letter: 0, holidays: true, settled: false, shown_home: false, plain: false, celebrated: 0, kept: None, kept_year: None };
        let text = path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            let (k, v) = (k.trim(), v.trim());
            match k {
                "colour" => s.theme = THEMES.iter().position(|t| t.0.eq_ignore_ascii_case(v)).unwrap_or(0),
                // One of the names, or a percentage.
                "size" => if let Some(n) = SIZES.iter().find(|t| t.0.eq_ignore_ascii_case(v)).map(|t| t.1).or(v.trim_end_matches('%').parse::<f32>().ok().map(|p| p / 100.0)) { if n.is_finite() { s.scale = n.clamp(0.4, 2.0); } },
                "high_performance" => s.fast = v == "yes", "full_rate_at_rest" => s.smooth = v == "yes", "graphics_card" => s.card = v == "yes",
                "check_for_updates" => s.check_updates = v != "no", "update_checked" => s.update_checked = v.parse().unwrap_or(0), "update_found" => s.update_found = Version::parse(v), "update_shown" => s.update_shown = Version::parse(v), "update_letter" => s.update_letter = v.parse().unwrap_or(0),
                "settled" => s.settled = v == "yes", "shown_home" => s.shown_home = v == "yes", "plain_settings" => s.plain = v == "yes", "holidays" => s.holidays = v != "no", "celebrated" => s.celebrated = v.parse().unwrap_or(0),
                k if KEYS.contains(&k) => s.keys[KEYS.iter().position(|n| *n == k).unwrap()] = v.parse().unwrap_or(0),
                "language" => s.lang = CHOICES.iter().position(|c| c.0 == v).unwrap_or(0),
                "hide_arrow" => s.hide_arrow = v == "yes", "yarn" => s.yarn = v == "yes", "free_owl" => s.free = v == "yes", "mischief" => s.mischief = LEVELS.iter().position(|l| l.0 == v).unwrap_or(0), "distance" => s.distance = v.parse().unwrap_or(0).min(FARTHEST), "side" => s.side = v.parse().unwrap_or(315) % 360, "any_side" => s.loose = v == "yes", "greeted" => s.greeted = v == "yes",
                _ => {}
            }
        }
        if dev::var("OWL_CLOCK").is_some() { s.keep_year(true); }
        s
    }
    fn facts(&self) -> Kept { Kept { settled: self.settled, shown_home: self.shown_home, update_checked: self.update_checked, update_found: self.update_found, update_shown: self.update_shown, update_letter: self.update_letter } }
    /// From now on, whatever becomes of these is only played.
    pub fn keep(&mut self) { if self.kept.is_none() { self.kept = Some(self.facts()); } }
    /// The same for the year that was celebrated, while the clock is not the real one.
    pub fn keep_year(&mut self, pretend: bool) { if pretend { self.kept_year.get_or_insert(self.celebrated); self.celebrated = 0; } else if let Some(y) = self.kept_year.take() { self.celebrated = y; } }
    pub fn text(&self) -> String {
        let yn = |b| if b { "yes" } else { "no" };
        let size = SIZES.iter().find(|t| (t.1 - self.scale).abs() < 0.004).map_or(format!("{:.0}%", self.scale * 100.0), |t| t.0.into());
        let k = self.kept.unwrap_or(self.facts()); let ver = |v: Option<Version>| v.map_or(String::new(), |v| v.to_string());
        format!("colour={}\r\nsize={}\r\nhide_arrow={}\r\nyarn={}\r\nfree_owl={}\r\nmischief={}\r\ndistance={}\r\nside={}\r\nany_side={}\r\ngreeted={}\r\nlanguage={}\r\nhigh_performance={}\r\nfull_rate_at_rest={}\r\ngraphics_card={}\r\n{}={}\r\n{}={}\r\n{}={}\r\n{}={}\r\ncheck_for_updates={}\r\nupdate_checked={}\r\nupdate_found={}\r\nupdate_shown={}\r\nupdate_letter={}\r\nholidays={}\r\ncelebrated={}\r\nsettled={}\r\nshown_home={}\r\n{}",
            THEMES[self.theme].0, size, yn(self.hide_arrow), yn(self.yarn), yn(self.free), LEVELS[self.mischief].0, self.distance, self.side, yn(self.loose), yn(self.greeted), CHOICES[self.lang].0, yn(self.fast), yn(self.smooth), yn(self.card), KEYS[0], self.keys[0], KEYS[1], self.keys[1], KEYS[2], self.keys[2], KEYS[3], self.keys[3], yn(self.check_updates), k.update_checked, ver(k.update_found), ver(k.update_shown), k.update_letter, yn(self.holidays), self.kept_year.unwrap_or(self.celebrated), yn(k.settled), yn(k.shown_home), if self.plain { "plain_settings=yes\r\n" } else { "" })
    }
}
pub fn write(text: &str) {
    let Some(p) = path() else { return };
    if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
    let _ = std::fs::write(p, text);
}

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "OwlCursor";
/// If the owl that made way was to start with Windows, this one does so in its place. Otherwise the old one would be back.
/// The installed one keeps it: that is the one to stay, and it brings its own updates.
pub fn take_over_autostart(from: &str) { if !super::install::place().is_some_and(|p| super::install::same(&p, Path::new(from))) { if let Ok(e) = std::env::current_exe() { move_autostart(from, &e); } } }
pub fn move_autostart(from: &str, to: &Path) { if starts_with_windows(from) { start_with_windows(Some(to)); } }
pub fn forget_autostart(exe: &str) { if starts_with_windows(exe) { start_with_windows(None); } }
/// The settings file, when somebody leaves for good.
pub fn forget() { if let Some(p) = path() { let _ = std::fs::remove_file(&p); if let Some(d) = p.parent() { let _ = std::fs::remove_dir(d); } } }
pub fn autostart() -> bool { std::env::current_exe().is_ok_and(|p| starts_with_windows(&p.display().to_string())) }
fn starts_with_windows(exe: &str) -> bool {
    let mut buf = [0u16; 1024]; let mut len = 2048u32;
    let ok = unsafe { RegGetValueW(HKEY_CURRENT_USER, super::wide(RUN).as_ptr(), super::wide(NAME).as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len) } == 0;
    ok && buf.starts_with(&super::wide(&format!("\"{exe}\"")))
}
pub fn set_autostart(on: bool) { if let Ok(e) = std::env::current_exe() { start_with_windows(on.then_some(&e)); } }
fn start_with_windows(exe: Option<&Path>) {
    let (run, name) = (super::wide(RUN), super::wide(NAME));
    unsafe { match exe {
        Some(e) => { let cmd = super::wide(&format!("\"{}\"", e.display())); RegSetKeyValueW(HKEY_CURRENT_USER, run.as_ptr(), name.as_ptr(), REG_SZ, cmd.as_ptr().cast(), cmd.len() as u32 * 2); }
        None => { RegDeleteKeyValueW(HKEY_CURRENT_USER, run.as_ptr(), name.as_ptr()); }
    } }
}
