//! Installing is a copy in the user's own folder, an entry in the Start menu and one among the installed apps. Nothing of
//! it needs an administrator, and the owl works just as well without: the program is the same file either way.
use super::{lang, settings, single, wide, HOST_CLASS};
use owl::update::Version;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::{Interface, HSTRING};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::{Controls::*, WindowsAndMessaging::*};

const ENTRY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\OwlCursor";
const NAME: &str = "Owl Cursor";
pub const REMOVE: &str = "--uninstall";

fn folder(var: &str) -> Option<PathBuf> { std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()) }
/// Where the installed owl lives.
pub fn place() -> Option<PathBuf> { Some(folder("LOCALAPPDATA")?.join("Programs").join(NAME).join("owl-cursor.exe")) }
fn shortcut() -> Option<PathBuf> { Some(folder("APPDATA")?.join(r"Microsoft\Windows\Start Menu\Programs").join(format!("{NAME}.lnk"))) }
pub fn same(a: &Path, b: &Path) -> bool { a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b) }
/// Is this the installed one?
pub fn is_this_it() -> bool { matches!((place(), std::env::current_exe()), (Some(p), Ok(e)) if same(&p, &e)) }

/// Put a copy in its place and start it. This one has to make way then.
pub fn install() -> Option<()> {
    let (exe, to) = (std::env::current_exe().ok()?, place()?); std::fs::create_dir_all(to.parent()?).ok()?;
    // An installed owl that has been updated since stays as it is.
    if single::version(&to.display().to_string()).is_none_or(|v| v <= Version::current()) { let new = to.with_extension("new"); std::fs::copy(&exe, &new).ok()?; std::fs::rename(&new, &to).ok()?; }
    let _ = std::thread::spawn({ let to = to.clone(); move || link(&to) }).join(); list(&to);
    settings::move_autostart(&exe.display().to_string(), &to);
    std::process::Command::new(&to).args([super::updater::AFTER, &std::process::id().to_string()]).spawn().ok().map(|_| ())
}
fn link(to: &Path) -> windows::core::Result<()> { unsafe {
    let Some(at) = shortcut() else { return Ok(()) }; if let Some(d) = at.parent() { let _ = std::fs::create_dir_all(d); }
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
    l.SetPath(&HSTRING::from(to.as_os_str()))?; if let Some(d) = to.parent() { l.SetWorkingDirectory(&HSTRING::from(d.as_os_str()))?; }
    l.cast::<IPersistFile>()?.Save(&HSTRING::from(at.as_os_str()), true)
} }
/// The entry in Windows' list of installed apps.
fn list(exe: &Path) {
    let e = exe.display(); let size = std::fs::metadata(exe).map_or(0, |m| m.len() / 1024) as u32;
    let text = [("DisplayName", NAME.to_string()), ("DisplayVersion", env!("CARGO_PKG_VERSION").into()), ("Publisher", NAME.into()), ("DisplayIcon", format!("{e}")), ("InstallLocation", exe.parent().map_or(String::new(), |d| d.display().to_string())),
        ("UninstallString", format!("\"{e}\" {REMOVE}")), ("QuietUninstallString", format!("\"{e}\" {REMOVE} --quiet")), ("URLInfoAbout", "https://github.com/JunkFilesDotExe/owl-cursor".into())];
    unsafe {
        for (n, v) in &text { let v = wide(v); RegSetKeyValueW(HKEY_CURRENT_USER, wide(ENTRY).as_ptr(), wide(n).as_ptr(), REG_SZ, v.as_ptr().cast(), v.len() as u32 * 2); }
        for (n, v) in [("NoModify", 1u32), ("NoRepair", 1), ("EstimatedSize", size)] { RegSetKeyValueW(HKEY_CURRENT_USER, wide(ENTRY).as_ptr(), wide(n).as_ptr(), REG_DWORD, (&raw const v).cast(), 4); }
    }
}
/// After an update the list should say so. Does nothing for an owl that is not installed.
pub fn freshen() { if is_this_it() { if let Some(p) = place() { list(&p); } } }

/// Started from the list of installed apps, in a process of its own.
pub fn asked_to_leave() -> bool { std::env::args().nth(1).as_deref() == Some(REMOVE) }
pub fn remove() {
    let quiet = std::env::args().nth(2).as_deref() == Some("--quiet"); let words = lang::resolve(settings::Settings::load().lang).words();
    let Some(exe) = place() else { return }; let mut forget = false;
    if !quiet { match ask(words) { Some(f) => forget = f, None => return } }
    // The installed owl says goodbye first. One that runs from somewhere else has nothing to do with this.
    unsafe {
        let host = FindWindowW(wide(HOST_CLASS).as_ptr(), std::ptr::null());
        if !host.is_null() { let mut pid = 0; GetWindowThreadProcessId(host, &mut pid); if single::program(pid).is_some_and(|p| same(Path::new(&p), &exe)) { PostMessageW(host, WM_CLOSE, 0, 0); let t = Instant::now(); while single::program(pid).is_some() && t.elapsed() < Duration::from_secs(8) { std::thread::sleep(Duration::from_millis(50)); } } }
        RegDeleteTreeW(HKEY_CURRENT_USER, wide(ENTRY).as_ptr());
    }
    settings::forget_autostart(&exe.display().to_string());
    if let Some(s) = shortcut() { let _ = std::fs::remove_file(s); }
    // Only what the owl put there itself, and the folders only if nothing else is in them.
    owl::update::tidy(&exe); let _ = std::fs::remove_file(exe.with_extension("new"));
    if std::fs::remove_file(&exe).is_err() { let _ = std::fs::rename(&exe, std::env::temp_dir().join(format!("owl-cursor-removed-{}.exe", std::process::id()))); } // a running program can be moved, not deleted
    if let Some(d) = exe.parent() { let _ = std::fs::remove_dir(d); }
    // The web view needs a moment to let go of its files.
    if let Some(d) = folder("LOCALAPPDATA").map(|d| d.join("OwlCursor")) { let web = d.join("WebView"); let t = Instant::now(); while web.exists() && std::fs::remove_dir_all(&web).is_err() && t.elapsed() < Duration::from_secs(10) { std::thread::sleep(Duration::from_millis(200)); } let _ = std::fs::remove_dir(d); }
    if forget { settings::forget(); }
}
/// None: keep the owl. Otherwise whether the settings go too.
fn ask(w: &lang::Words) -> Option<bool> { unsafe {
    let (title, main, tick, yes, no) = (wide(NAME), wide(w.leave), wide(w.leave_settings), wide(w.leave_yes), wide(w.leave_no));
    let buttons = [TASKDIALOG_BUTTON { nButtonID: 100, pszButtonText: yes.as_ptr() }, TASKDIALOG_BUTTON { nButtonID: IDCANCEL, pszButtonText: no.as_ptr() }];
    let mut c: TASKDIALOGCONFIG = std::mem::zeroed(); c.cbSize = size_of::<TASKDIALOGCONFIG>() as u32; c.hInstance = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()); c.dwFlags = TDF_ALLOW_DIALOG_CANCELLATION; c.pszWindowTitle = title.as_ptr(); c.pszMainInstruction = main.as_ptr(); c.pszVerificationText = tick.as_ptr();
    c.Anonymous1.pszMainIcon = 1 as _; c.cButtons = 2; c.pButtons = buttons.as_ptr(); c.nDefaultButton = 100; let (mut pick, mut ticked) = (0, 0);
    (TaskDialogIndirect(&c, &mut pick, std::ptr::null_mut(), &mut ticked) >= 0 && pick == 100).then_some(ticked != 0)
} }
