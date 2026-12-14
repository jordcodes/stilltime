use std::time::{Duration, Instant};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Phase {
    Idle,
    Running,
    Paused,
    Completed,
    Overtime,
}

/// The caller supplies monotonic timestamps so tests need no wall clock or sleeps.
#[derive(Default)]
pub struct Timer {
    limit: u32,
    elapsed: Duration,
    since: Option<Instant>,
    started: bool,
    rang: bool,
}
impl Timer {
    pub fn new(limit: u32) -> Self {
        Self {
            limit,
            ..Self::default()
        }
    }
    pub fn active(&self) -> bool {
        self.since.is_some()
    }
    pub fn started(&self) -> bool {
        self.started
    }
    fn spent(&self, now: Instant) -> Duration {
        self.elapsed
            + self
                .since
                .map_or(Duration::ZERO, |at| now.saturating_duration_since(at))
    }
    pub fn toggle(&mut self, now: Instant) {
        if self.active() {
            self.elapsed = self.spent(now);
            self.since = None
        } else if self.limit > 0 || self.started {
            self.since = Some(now);
            self.started = true;
        }
    }
    pub fn adjust(&mut self, delta: i32) {
        let floor = u32::from(!self.started && self.limit > 0);
        self.limit = self.limit.saturating_add_signed(delta).clamp(floor, 86400)
    }
    pub fn read(&self, now: Instant) -> (Phase, i64) {
        let left = self.limit as i64 - self.spent(now).as_secs() as i64;
        let phase = if !self.started {
            Phase::Idle
        } else if !self.active() {
            Phase::Paused
        } else if left > 0 {
            Phase::Running
        } else if left == 0 {
            Phase::Completed
        } else {
            Phase::Overtime
        };
        (phase, left)
    }
    pub fn next(&self, now: Instant) -> Option<Duration> {
        self.active()
            .then(|| Duration::from_nanos(1_000_000_000 - self.spent(now).subsec_nanos() as u64))
    }
    pub fn bell_due(&mut self, now: Instant) -> bool {
        let due = self.started && !self.rang && self.read(now).1 <= 0;
        self.rang |= due;
        due
    }
}
pub fn digits(seconds: i64) -> String {
    let n = seconds.unsigned_abs();
    format!(
        "{}{:02}:{:02}",
        if seconds < 0 { "+" } else { "" },
        n / 60,
        n % 60
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }
    #[test]
    fn stalled_event_loop() {
        let s = Instant::now();
        let mut t = Timer::new(600);
        t.toggle(s);
        assert_eq!(t.read(at(s, 599999)), (Phase::Running, 1));
        assert_eq!(t.next(at(s, 599999)), Some(Duration::from_millis(1)));
        assert_eq!(t.read(at(s, 600000)), (Phase::Completed, 0));
        assert_eq!(t.read(at(s, 613250)), (Phase::Overtime, -13));
        assert!(t.bell_due(at(s, 613250)));
        assert!(!t.bell_due(at(s, 614000)));
        assert_eq!(digits(-13), "+00:13");
    }
    #[test]
    fn preserve_fraction_on_pause() {
        let s = Instant::now();
        let mut t = Timer::new(5);
        t.toggle(s);
        t.toggle(at(s, 750));
        assert_eq!(t.read(at(s, 9999)), (Phase::Paused, 5));
        assert_eq!(t.next(s), None);
        t.toggle(at(s, 10000));
        assert_eq!(t.read(at(s, 10250)), (Phase::Running, 4));
    }
    #[test]
    fn adjustment_and_reset() {
        let s = Instant::now();
        let mut t = Timer::new(10);
        t.toggle(s);
        t.adjust(-20);
        assert_eq!(t.read(at(s, 2000)).1, -2);
        t.adjust(30);
        assert_eq!(t.read(at(s, 2000)).1, 28);
        t = Timer::new(10);
        assert_eq!(t.read(s), (Phase::Idle, 10));
        assert!(!t.started());
    }
    #[test]
    fn untimed() {
        let mut t = Timer::default();
        t.toggle(Instant::now());
        assert!(!t.active())
    }
}
