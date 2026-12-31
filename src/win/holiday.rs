//! The holidays: looks at the PC's clock, and gives the owl its hat and its cues.
use super::{scout, App};
use owl::{calendar::*, Act, Hat};
use std::{sync::atomic::Ordering::Relaxed, time::{Duration, Instant}};
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetTickCount};

const PRETEND: bool = cfg!(feature = "pretend-holidays");
pub struct Holiday { was: Option<Act>, /** Only for trying it out: this clock, set at that time. */ pretend: Option<(Clock, Instant)>, pub again: Option<Instant>, /** The owl has only just come onto the screen. */ pub fresh: bool }
impl Holiday {
    pub fn new() -> Holiday {
        let say = if PRETEND { std::env::var("OWL_CLOCK").unwrap_or("2026-12-31 23:59:46".into()) } else { String::new() };
        Holiday { was: None, pretend: Clock::parse(&say).map(|c| (c, Instant::now())), again: None, fresh: true }
    }
    #[cfg(feature = "pretend-holidays")]
    pub fn set_clock(&mut self, to: &str) { self.pretend = Clock::parse(to).map(|c| (c, Instant::now())); self.again = None; }
    pub fn now(&self) -> Clock {
        if let Some((c, since)) = self.pretend { return c.later(since.elapsed().as_secs_f64()); }
        let t = unsafe { let mut t = std::mem::zeroed(); GetLocalTime(&mut t); t };
        Clock { year: t.wYear as u32, month: t.wMonth as u32, day: t.wDay as u32, second: t.wHour as f64 * 3600.0 + t.wMinute as f64 * 60.0 + t.wSecond as f64 + t.wMilliseconds as f64 / 1000.0 }
    }
}
impl App {
    /// Is there a scene, or will there be one within half a minute? Nothing else should start then.
    pub fn party_is_on(&self) -> bool {
        self.owl.act().is_some() || (self.set.holidays && match self.holiday.now().later(30.0).cue(self.set.celebrated) { Cue::Count(_) | Cue::Midnight(_) => true, Cue::Missed(_) => !self.introducing(), _ => false }) // the other way round, both would wait for ever
    }
    /// Once a frame, before the owl moves. This is not reached while a full-screen program runs or the owl is paused, so
    /// whatever falls into that time counts as missed.
    pub unsafe fn celebrate(&mut self) {
        let clock = self.holiday.now(); let was = self.holiday.was; let act = self.owl.act();
        // On demand: whatever the clock says, and nothing of it is written down.
        if self.owl.hold { self.owl.hat = Hat::Party; self.owl.snows = false; if act != Some(Act::Midnight) { self.owl.midnight(2027); } self.holiday.was = None; self.holiday.fresh = false; return; }
        self.owl.hat = if self.set.holidays { clock.hat() } else { Hat::None };
        self.owl.snows = self.set.holidays && clock.festive() && !scout::WATCHING.load(Relaxed);
        if !self.set.holidays { if act.is_some() { self.owl.stop_party(); } self.holiday.was = None; self.holiday.fresh = false; return; }
        // It counts as celebrated once there was somebody to see it. Watching the last seconds go by takes no hands.
        let here = GetTickCount().wrapping_sub(self.last_input) < 5 * 60 * 1000;
        if (was == Some(Act::Midnight) && act.is_none() && here) || (act == Some(Act::Show) && was != act) { self.set.celebrated = clock.year; self.save(); if PRETEND && was == Some(Act::Midnight) { self.holiday.again = Some(Instant::now()); } }
        if self.holiday.again.is_some_and(|t| t.elapsed() > Duration::from_secs(5)) { self.holiday.again = None; self.set.celebrated = 0; }
        // Not over a video or a game; there will be time afterwards.
        if scout::WATCHING.load(Relaxed) { if act.is_some() { self.owl.stop_party(); } self.holiday.was = None; return; }
        match (clock.cue(self.set.celebrated), act) {
            (Cue::Count(n), None | Some(Act::Count)) => self.owl.count(n),
            (Cue::Midnight(y), None | Some(Act::Count)) => self.owl.midnight(y),
            // Whoever has only just met the owl gets that first.
            (Cue::Missed(_), None) if self.introducing() => {}
            (Cue::Missed(y), None) => self.owl.sleep_it_off(y, self.holiday.fresh),
            // The clock was changed in the middle of it.
            (_, Some(Act::Count)) => self.owl.stop_party(),
            _ => {}
        }
        self.holiday.was = self.owl.act(); self.holiday.fresh = false;
    }
}
