//! A player's heart: the PE flight spends, filling again by itself.

use crate::roster::{Special, Stats};

/// Seconds a heart (not a Redline one) stays locked after running dry.
pub const LOCKOUT: f32 = 6.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heart {
    pub pe: f32,
    /// Seconds since PE was last spent.
    idle: f32,
    /// Seconds it stays locked, run dry.
    pub locked: f32,
    /// A Redline heart run dry: filling at its kind's Redline pace until full.
    dry: bool,
    /// Whether it has been filled to its first full.
    started: bool,
}

impl Heart {
    /// Whether it can pay for flight now.
    pub fn usable(&self) -> bool {
        self.locked <= 0.0 && self.pe > 0.0
    }

    /// Spends `amount`; false (and nothing spent) while it is locked. Running dry locks it, or a
    /// Redline heart starts filling at once.
    pub fn spend(&mut self, amount: f32, stats: &Stats) -> bool {
        if self.locked > 0.0 {
            return false;
        }
        self.idle = 0.0;
        self.pe -= amount;
        if self.pe <= 0.0 {
            self.pe = 0.0;
            if stats.special == Special::Redline {
                self.dry = true;
            } else if stats.kind.locks() {
                self.locked = LOCKOUT;
            }
        }
        true
    }

    /// `seconds` pass: a locked heart waits; otherwise it fills, after its wait (at once, and at
    /// its kind's Redline pace, when a Redline heart ran dry).
    pub fn tick(&mut self, seconds: f32, stats: &Stats) {
        if !self.started {
            self.started = true;
            self.pe = stats.max;
        }
        self.pe = self.pe.min(stats.max);
        if self.locked > 0.0 {
            self.locked = (self.locked - seconds).max(0.0);
            return;
        }
        self.idle += seconds;
        if self.dry {
            self.pe = (self.pe + stats.rate() * stats.kind.redline() * seconds).min(stats.max);
            if self.pe >= stats.max {
                self.dry = false;
            }
        } else if self.idle >= stats.kind.wait_seconds() {
            self.pe = (self.pe + stats.rate() * seconds).min(stats.max);
        }
    }

    /// Creative: always full.
    pub fn fill(&mut self, stats: &Stats) {
        self.started = true;
        self.pe = stats.max;
        self.locked = 0.0;
        self.dry = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roster::stats;

    fn drain(h: &mut Heart, s: &Stats) {
        while h.usable() {
            h.spend(0.1, s);
        }
    }

    #[test]
    fn a_new_heart_is_full_and_fills_after_its_wait() {
        let s = stats(Some("lunatic:hakurei_reimu"));
        let mut h = Heart::default();
        h.tick(0.05, &s);
        assert_eq!(h.pe, 22.0);
        h.spend(10.0, &s);
        h.tick(3.9, &s);
        assert_eq!(h.pe, 12.0, "balanced waits 4 s");
        h.tick(1.0, &s);
        assert!(h.pe > 12.0);
    }

    #[test]
    fn a_plain_heart_locks_when_dry() {
        let s = stats(Some("lunatic:hakurei_reimu"));
        let mut h = Heart::default();
        h.tick(0.05, &s);
        drain(&mut h, &s);
        assert!(h.locked > 0.0 && !h.usable());
        assert!(!h.spend(1.0, &s));
        h.tick(LOCKOUT, &s);
        assert_eq!(h.locked, 0.0);
        assert_eq!(h.pe, 0.0, "then it waits as usual");
    }

    #[test]
    fn a_redline_heart_refills_at_once_at_its_kinds_pace() {
        let s = stats(Some("lunatic:inubashiri_momiji"));
        let mut h = Heart::default();
        h.tick(0.05, &s);
        drain(&mut h, &s);
        assert_eq!(h.locked, 0.0, "no lockout");
        h.tick(1.0, &s);
        assert!((h.pe - s.rate()).abs() < 1e-3, "a Balanced heart: no faster than usual");
        let s = stats(Some("lunatic:hong_meiling"));
        let mut h = Heart::default();
        h.tick(0.05, &s);
        drain(&mut h, &s);
        h.tick(1.0, &s);
        assert!((h.pe - s.rate() * 2.5).abs() < 1e-3, "a Capacity heart: far faster");
        h.tick(60.0, &s);
        assert_eq!(h.pe, s.max);
        let s = stats(Some("lunatic:inubashiri_momiji"));
        h.tick(10.0, &s);
        assert_eq!(h.pe, s.max);
    }

    #[test]
    fn a_fairys_heart_shrugs_off_running_dry() {
        let s = stats(Some("lunatic:cirno"));
        let mut h = Heart::default();
        h.tick(0.05, &s);
        drain(&mut h, &s);
        assert_eq!(h.locked, 0.0, "no lockout");
        h.tick(1.0, &s);
        assert_eq!(h.pe, 0.0, "and no hurry: it waits as ever");
        h.tick(1.0, &s);
        assert!((h.pe - s.rate()).abs() < 1e-3, "then fills at its usual pace");
    }

    #[test]
    fn flight_is_short() {
        let s = stats(Some("lunatic:hakurei_reimu"));
        let mut h = Heart::default();
        h.tick(0.05, &s);
        let mut ticks = 0;
        while h.usable() {
            h.spend(crate::FLY_PE / 20.0, &s);
            ticks += 1;
        }
        assert!((200..=240).contains(&ticks), "about 11 seconds aloft: {ticks}");
    }
}
