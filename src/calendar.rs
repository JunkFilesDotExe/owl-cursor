//! Which part of the holidays it is, by the clock on the wall.
use crate::Hat;

/// Local date, and the seconds since midnight.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Clock { pub year: u32, pub month: u32, pub day: u32, pub second: f64 }
const DAY: f64 = 86400.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cue {
    Nothing,
    /// So many seconds to midnight.
    Count(u32),
    /// This year begins now.
    Midnight(u32),
    /// This year has begun, and it has not been celebrated yet.
    Missed(u32),
}
impl Clock {
    /// "2026-12-31 23:59:45"
    pub fn parse(s: &str) -> Option<Clock> {
        let (d, t) = s.trim().split_once(' ')?; let three = |s: &str, by: char| { let mut v = s.split(by).map(|n| n.parse::<u32>().ok()); Some((v.next()??, v.next()??, v.next()??)) };
        let ((year, month, day), (h, m, s)) = (three(d, '-')?, three(t, ':')?); Some(Clock { year, month, day, second: (h * 3600 + m * 60 + s) as f64 })
    }
    pub fn later(mut self, seconds: f64) -> Clock {
        self.second += seconds;
        while self.second >= DAY {
            let leap = self.year % 4 == 0 && (self.year % 100 != 0 || self.year % 400 == 0);
            let days = match self.month { 2 => 28 + leap as u32, 4 | 6 | 9 | 11 => 30, _ => 31 };
            self.second -= DAY; self.day += 1; if self.day > days { self.day = 1; self.month += 1; } if self.month > 12 { self.month = 1; self.year += 1; }
        }
        self
    }
    /// The holidays: from the middle of December to the middle of January, when the old calendar has its New Year.
    pub fn festive(&self) -> bool { matches!((self.month, self.day), (12, 15..) | (1, ..=14)) }
    pub fn hat(&self) -> Hat { if !self.festive() { Hat::None } else if (self.month, self.day) == (12, 31) || self.month == 1 { Hat::Party } else { Hat::Winter } }
    /// `celebrated`: the last year whose beginning somebody has seen.
    pub fn cue(&self, celebrated: u32) -> Cue {
        match (self.month, self.day) {
            (12, 31) if self.second >= DAY - 10.0 && celebrated <= self.year => Cue::Count((DAY - self.second).ceil() as u32),
            (1, d) if d <= 14 && celebrated < self.year => if d == 1 && self.second < 3.0 { Cue::Midnight(self.year) } else { Cue::Missed(self.year) },
            _ => Cue::Nothing,
        }
    }
}
