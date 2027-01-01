//! The owl's errand when there is a new version: carry a sign to the tray icon, plant it, come back; and if nobody
//! takes any notice, fetch it again and carry the news as a letter in its beak, for a minute once a day.
use super::{arrow, dev, lang, scout, sign::*, updater::{self, *}, App};
use owl::{update::Version, Input, Trick, rig::SIZE as BODY_SIZE};
use std::{sync::atomic::Ordering::Relaxed, time::{Duration, Instant}};
use windows_sys::Win32::UI::WindowsAndMessaging::PostQuitMessage;

/// How long the sign stands, in seconds during which somebody is there to see it.
fn stands(pretend: bool) -> f32 { if cfg!(feature = "test-updates") { 5.0 } else if pretend { 20.0 } else { 75.0 } }
/// How long the owl carries the letter, counted the same way, and how long after that it leaves it away.
fn carries(pretend: bool) -> f32 { if cfg!(feature = "test-updates") { 5.0 } else if pretend { 20.0 } else { 60.0 } }
fn at_home() -> f32 { if cfg!(feature = "test-updates") || dev::on() { 6.0 } else { 40.0 } }
fn apart(pretend: bool) -> u64 { if cfg!(feature = "test-updates") { 15 } else if pretend { 60 } else { 24 * 3600 } }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage { Waiting(Instant), Going(Instant), Planting(Instant), Standing(f32), Fetching(Instant), Lifting(Instant), Letter(f32), Resting, Working, Failed(Instant) }
/// `home`: not news at all, but the owl showing where it lives, once, after the settings have been closed for the first time.
pub struct News { pub version: Version, pub home: bool, pub stage: Stage, pub failed: bool, sign: Option<Sign>, near: Option<Instant> }

impl App {
    pub fn sign(&mut self) -> Option<&mut Sign> { self.news.as_mut()?.sign.as_mut() }
    fn flying(&self) -> bool { self.news.as_ref().is_some_and(|n| matches!(n.stage, Stage::Going(_) | Stage::Planting(_) | Stage::Fetching(_) | Stage::Lifting(_))) }
    /// The owl leaves the pointer for this, so the arrow has to be there meanwhile.
    pub fn needs_arrow(&self) -> bool { self.flying() || self.perching() || self.is_free() }
    /// With the pointer on the sign, the owl waits on top of it instead of standing on the words.
    fn perching(&self) -> bool { self.news.as_ref().is_some_and(|n| n.sign.as_ref().is_some_and(|s| s.hot)) }
    pub fn hide_sign(&mut self) { if let Some(s) = self.sign() { s.hide(); } }
    /// A full-screen program or a pause came in between: start that part of the errand again afterwards.
    pub fn interrupt_errand(&mut self, from_the_start: bool) {
        self.hide_sign(); let Some(n) = &mut self.news else { return }; n.near = None;
        match n.stage { Stage::Going(_) | Stage::Planting(_) | Stage::Waiting(_) => { n.sign = None; n.stage = Stage::Waiting(Instant::now()); } Stage::Standing(_) | Stage::Failed(_) | Stage::Fetching(_) | Stage::Lifting(_) if from_the_start => { n.sign = None; n.stage = Stage::Waiting(Instant::now()); } Stage::Fetching(_) | Stage::Lifting(_) => n.stage = Stage::Standing(3.0), _ => {} }
    }
    /// The screens were rearranged: the sign may stand in the wrong place now.
    pub fn replant(&mut self) { if let Some(n) = &mut self.news { if n.sign.is_some() && n.stage != Stage::Working { n.sign = None; n.near = None; n.stage = Stage::Waiting(Instant::now()); } } }

    /// What the updater's thread has to say.
    pub unsafe fn hear_news(&mut self) {
        for h in news() { match h {
            Heard::Checked(when) => { self.set.update_checked = when; self.save(); if self.asked == Some(Answer::Asking) { self.asked = Some(Answer::Newest); self.show_answer(); } }
            Heard::Silence => { self.asked = Some(Answer::Silence); self.show_answer(); }
            Heard::Found(v) => {
                // Whoever asks by hand gets the sign again, even if it has stood before.
                let by_hand = matches!(self.asked, Some(Answer::Asking | Answer::Newest)); if by_hand { self.asked = Some(Answer::Newer(v)); self.show_answer(); if self.news.as_ref().is_some_and(|n| matches!(n.stage, Stage::Resting | Stage::Letter(_))) { self.news = None; } }
                let seen = self.set.update_shown == Some(v) && !by_hand; self.new_version(v, seen); self.set.update_found = Some(v); self.save(); }
            Heard::Installed => { self.hide_sign(); PostQuitMessage(0); return; }
            Heard::Failed => self.installing_failed(),
        } }
    }
    pub fn installing_failed(&mut self) { if let Some(n) = &mut self.news { n.failed = true; n.stage = if n.sign.is_some() { Stage::Failed(Instant::now()) } else { self.owl.play(Trick::Ruffle); Stage::Resting }; } }
    /// `seen`: the sign for this version has stood already, so only the letter is left, when its time comes.
    pub fn new_version(&mut self, v: Version, seen: bool) {
        // Showing its home goes first. What was found is in the settings, and comes up again after that.
        if self.news.as_ref().is_some_and(|n| n.version >= v || n.home || n.stage == Stage::Working) { return; }
        self.news = Some(News { version: v, home: false, stage: if seen { Stage::Resting } else { Stage::Waiting(Instant::now()) }, failed: false, sign: None, near: None });
    }
    /// Fly to the icon and put up the sign that says so.
    pub fn show_home(&mut self) {
        if self.news.as_ref().is_some_and(|n| n.home || !matches!(n.stage, Stage::Waiting(_) | Stage::Resting)) { return; }
        self.news = Some(News { version: Version::current(), home: true, stage: Stage::Waiting(Instant::now()), failed: false, sign: None, near: None });
    }
    /// Somebody is still being introduced to the owl, so whatever else it has to tell can wait.
    pub fn introducing(&self) -> bool { !self.set.shown_home || self.news.as_ref().is_some_and(|n| n.home) }
    pub fn install_update(&mut self) {
        let Some(n) = &mut self.news else { return }; if n.home || n.stage == Stage::Working { return; }
        if n.sign.is_some() && !matches!(n.stage, Stage::Standing(_) | Stage::Failed(_) | Stage::Planting(_)) { n.sign = None; }
        n.stage = Stage::Working; if self.dev.update { self.pretend_to_install(); } else { let _ = self.updates.send(Tell::Install(n.version)); }
    }
    pub fn sign_clicked(&mut self) {
        if let Some(n) = self.news.as_mut().filter(|n| n.home) { if matches!(n.stage, Stage::Standing(_) | Stage::Planting(_)) { n.stage = Stage::Fetching(Instant::now()); if let Some(s) = &mut n.sign { s.hot = false; } self.set.shown_home = true; self.save(); unsafe { self.open_panel(); } } return; }
        if self.news.as_ref().is_some_and(|n| matches!(n.stage, Stage::Standing(_) | Stage::Planting(_) | Stage::Failed(_))) { self.install_update(); } }

    /// Before the owl moves: on an errand it has somewhere else to be than at the pointer.
    pub unsafe fn plan_errand(&mut self, now: Instant, dt: Duration, i: Input) -> Input {
        let (inst, k, kept) = (self.inst, i.unit, (self.set.update_shown, self.set.update_letter, self.set.shown_home)); let busy = self.held.contains(&true) || now - self.last_key < Duration::from_secs(2); let party = self.party_is_on(); let elsewhere = party || scout::WATCHING.load(Relaxed); let there = self.idle_for() < 20.0 && !elsewhere; if elsewhere { self.interrupt_errand(party); }
        let pretend = self.dev.update; let owl_at = (self.owl.x, self.owl.y); let tall = 108.0 * k * self.owl.rig.x[BODY_SIZE];
        let w = lang::resolve(self.set.lang).words(); let Some(n) = &mut self.news else { return i };
        let mut letter = matches!(n.stage, Stage::Letter(_)) || (n.stage == Stage::Working && n.sign.is_none());
        let mut done = false; let hot = n.sign.as_ref().is_some_and(|s| s.hot); let plain = i;
        let target = |n: &News| n.sign.as_ref().map(|s| (s.place.x, s.place.y));
        let arrived = |n: &mut News, since: Instant| { let (x, y) = target(n).unwrap_or(owl_at); if (owl_at.0 - x).hypot(owl_at.1 - y) > 2.0 { n.near = None; } else if n.near.is_none() { n.near = Some(now); }
            n.near.is_some_and(|t| now - t > Duration::from_millis(160)) || now - since > Duration::from_secs(15) };
        match n.stage {
            Stage::Waiting(since) => {
                // Not in the middle of something, and not to an empty room.
                if now - since < Duration::from_millis(1500) || busy || !there || self.owl.asleep() { if busy || !there { n.stage = Stage::Waiting(now); } self.owl.mail = false; return plain; }
                if let Some(at) = scout::whereabouts() {
                    let says = (w.is_here)(&n.version.to_string());
                    n.sign = if n.home { Sign::new(inst, at, &[w.home, w.home_hot], tall) } else { Sign::new(inst, at, &[&says, w.update, w.updating, w.update_failed], tall) };
                    n.stage = if n.sign.is_some() { Stage::Going(now) } else { Stage::Resting };
                }
            }
            Stage::Going(since) => if arrived(n, since) { n.near = None; n.stage = Stage::Planting(now); self.owl.play(Trick::Hoot); },
            Stage::Planting(since) => if now - since > Duration::from_millis(1600) { n.stage = Stage::Standing(if n.home { at_home() } else { stands(pretend) }); if n.home { self.set.shown_home = true; } },
            Stage::Standing(left) => {
                let left = if there && !hot { left - dt.as_secs_f32().min(0.5) } else { left }; n.stage = Stage::Standing(left);
                if left <= 0.0 && !busy { n.stage = Stage::Fetching(now); if !n.home { self.set.update_shown = Some(n.version); } }
            }
            Stage::Fetching(since) => if arrived(n, since) { n.near = None; n.stage = Stage::Lifting(now); },
            Stage::Lifting(since) if n.home => if now - since > Duration::from_millis(500) { done = true; },
            Stage::Lifting(since) => if now - since > Duration::from_millis(500) { n.sign = None; n.stage = Stage::Letter(carries(pretend)); self.set.update_letter = updater::now(); letter = true; self.owl.play(Trick::Flap); },
            Stage::Failed(since) => if now - since > Duration::from_secs(4) { n.stage = Stage::Standing(stands(pretend)); },
            Stage::Letter(left) => if there { n.stage = if left > 0.0 { Stage::Letter(left - dt.as_secs_f32().min(0.5)) } else { Stage::Resting }; },
            // A clock that was set back must not keep the letter away for longer.
            Stage::Resting => if there && !busy && !self.owl.asleep() && updater::now().abs_diff(self.set.update_letter) >= apart(pretend) { n.stage = Stage::Letter(carries(pretend)); self.set.update_letter = updater::now(); self.owl.play(Trick::Ruffle); },
            Stage::Working => {}
        }
        if done { self.news = None; self.owl.play(Trick::Flap); self.save(); if let Some(v) = self.set.update_found.filter(|v| *v > Version::current()) { self.new_version(v, self.set.update_shown == Some(v)); } return plain; }
        self.owl.mail = letter && !party; // it needs its beak for the horn
        let there = target(n); let away = self.flying() || self.perching();
        if (self.set.update_shown, self.set.update_letter, self.set.shown_home) != kept { self.save(); }
        // It waits for the real arrow to be back before it leaves.
        match there { Some((x, y)) if away && !arrow::hidden() => Input { x, y, unit: i.unit, hour: i.hour, room_top: super::ROOMY, room_left: super::ROOMY, room_right: super::ROOMY, ..Default::default() }, _ => plain }
    }
    /// After the owl has moved: the sign hangs from its feet, or stands where it was planted.
    pub unsafe fn move_sign(&mut self) {
        let party = self.party_is_on();
        let (x, y) = (self.owl.x, self.owl.y); let w = lang::resolve(self.set.lang).words(); let hidden = arrow::hidden();
        let owl = self.card.window().unwrap_or(self.layer.hwnd); let Some(n) = &mut self.news else { return }; let stage = n.stage; let says = if n.home { w.home.to_string() } else { (w.is_here)(&n.version.to_string()) }; let hot = if n.home { w.home_hot } else { w.update }; let Some(s) = &mut n.sign else { return }; let at = s.place;
        if scout::WATCHING.load(Relaxed) || party { s.hide(); return; } // a film goes first, and so does New Year
        match stage {
            Stage::Going(_) => if !hidden { s.show(owl, x, y, &says, false) },
            Stage::Working => s.show(owl, at.x, at.y, w.updating, true), Stage::Failed(_) => s.show(owl, at.x, at.y, w.update_failed, false),
            _ => if s.hot && matches!(stage, Stage::Standing(_) | Stage::Planting(_)) { s.show(owl, at.x, at.y, hot, true) } else { s.show(owl, at.x, at.y, &says, false) },
        }
    }
}
