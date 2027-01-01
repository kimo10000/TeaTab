//! Tab policy is independent of COM. Only the UI thread owns the views.
use crate::budget::{Budget, Physical};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    Lazy,
    #[default]
    Active,
    Warm(Instant),
    Suspending(u64),
    Suspended,
    Waking(Instant),
    Unloaded(Position),
}

impl State {
    pub fn hide(&mut self, now: Instant) {
        if *self == Self::Active {
            *self = Self::Warm(now);
        }
    }

    pub fn wake(&mut self, confirmed: bool, now: Instant) {
        // Revoke an in-flight suspension ticket even if Resume itself fails.
        *self = if confirmed {
            State::Warm(now)
        } else {
            State::Waking(now + Duration::from_secs(10))
        };
    }

    /// A late callback must never change a reselected tab or a newer request.
    pub fn finish(&mut self, ticket: u64, confirmed: bool, now: Instant) -> bool {
        if *self != Self::Suspending(ticket) {
            return false;
        }
        *self = if confirmed {
            Self::Suspended
        } else {
            Self::Warm(now)
        };
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    Balanced,
    Eco,
    Performance,
    Custom,
}

#[derive(Clone, Copy, Debug)]
pub struct Policy {
    pub mode: Mode,
    pub warm_limit: usize,
    pub idle: Duration,
    pub unload: Option<Duration>,
    pub budget: Budget,
    pub target: Option<usize>,
    pub pressure: bool,
}

impl Policy {
    pub fn preset(mode: Mode) -> Self {
        let (warm_limit, seconds, unload, budget) = match mode {
            Mode::Performance => (usize::MAX, 300, None, Budget::Off),
            Mode::Eco => (1, 30, Some(300), Budget::Automatic),
            Mode::Balanced | Mode::Custom => (6, 300, Some(1800), Budget::Automatic),
        };
        Self {
            mode,
            warm_limit,
            idle: Duration::from_secs(seconds),
            unload: unload.map(Duration::from_secs),
            budget,
            target: None,
            pressure: false,
        }
    }

    pub fn launch(args: &[String]) -> Self {
        let option = |name: &str| args.iter().find_map(|v| v.strip_prefix(name));
        let mut policy = Self::preset(match option("--mode=") {
            Some("performance") => Mode::Performance,
            Some("eco") => Mode::Eco,
            Some("custom") => Mode::Custom,
            _ => Mode::Balanced,
        });
        if let Some(value) = option("--unload-seconds=") {
            policy.unload = value
                .parse()
                .ok()
                .filter(|&s| s > 0)
                .map(Duration::from_secs);
            policy.mode = Mode::Custom;
        }
        if let Some(count) = option("--warm-tabs=").and_then(|v| v.parse().ok()) {
            policy.warm_limit = count;
            policy.mode = Mode::Custom;
        }
        if let Some(seconds) = option("--idle-seconds=").and_then(|v| v.parse::<u64>().ok()) {
            policy.idle = Duration::from_secs(seconds.max(1));
            policy.mode = Mode::Custom;
        }
        if let Some(value) = option("--budget-mib=") {
            policy.budget = Budget::parse(value);
            policy.mode = Mode::Custom;
        }
        policy
    }

    pub fn unloading_enabled(&self) -> bool {
        self.unload.is_some()
    }

    pub fn deadline(&self, since: Instant) -> Option<Instant> {
        since.checked_add(self.unload?)
    }

    // Only a complete private working set can trigger the optional soft budget.
    pub fn sample(&mut self, resident: Option<usize>, physical: Option<Physical>) {
        self.target = self.budget.target(physical);
        self.pressure = match (self.target, resident) {
            (Some(limit), Some(bytes)) if self.pressure => bytes > limit - limit / 10,
            (Some(limit), Some(bytes)) => bytes > limit,
            _ => false,
        };
    }

    pub fn candidate(
        &self,
        tabs: impl Iterator<Item = (usize, State)>,
        now: Instant,
    ) -> Option<usize> {
        let mut warm = 0;
        let mut oldest = None;
        for (index, state) in tabs {
            if let State::Warm(since) = state {
                warm += 1;
                if now.duration_since(since) >= self.idle
                    || self.deadline(since).is_some_and(|due| due <= now)
                {
                    oldest = Some(oldest.map_or((since, index), |t| (since, index).min(t)));
                }
            }
        }
        let (since, index) = oldest?;
        if !self.pressure
            && warm <= self.warm_limit
            && self.deadline(since).is_none_or(|due| due > now)
        {
            return None;
        }
        Some(index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaving_a_lazy_tab_does_not_materialize_it() {
        let mut state = State::Lazy;
        state.hide(Instant::now());
        assert_eq!(state, State::Lazy);
    }

    #[test]
    fn unloading_is_age_based_and_never_selects_an_unloaded_view() {
        let start = Instant::now();
        let config = |value: &str| Policy::launch(&[value.into()]);
        let balanced = Policy::launch(&[]);
        let eco = config("--mode=eco");
        let performance = config("--mode=performance");
        assert!(balanced.unloading_enabled());
        assert_eq!(
            balanced.deadline(start),
            Some(start + Duration::from_secs(1800))
        );
        assert_eq!(eco.deadline(start), Some(start + Duration::from_secs(300)));
        assert_eq!(performance.deadline(start), None);
        assert!(!config("--unload-seconds=0").unloading_enabled());
        assert!(!config("--unload-seconds=-3").unloading_enabled());
        let p = config("--unload-seconds=2");
        let tabs = [State::Unloaded(Position::default()), State::Warm(start)];
        assert_eq!(p.candidate(tabs.into_iter().enumerate(), start), None);
        let later = start + Duration::from_secs(2);
        assert_eq!(p.candidate(tabs.into_iter().enumerate(), later), Some(1));
        let mut discarded = tabs[0];
        discarded.hide(later);
        assert!(!discarded.finish(7, true, later));
        assert_eq!(discarded, tabs[0]);
    }

    #[test]
    fn unavailable_resume_invalidates_the_pending_ticket_before_retry() {
        let now = Instant::now();
        let mut state = State::Suspending(37);
        state.wake(false, now);
        assert!(!state.finish(37, true, now));
        assert!(!matches!(state, State::Warm(_) | State::Suspended));
        state.wake(true, now);
        assert_eq!(state, State::Warm(now));
        state = State::Suspending(38);
        assert!(state.finish(38, false, now));
        state.wake(false, now);
        assert!(matches!(state, State::Waking(_)));
    }

    #[test]
    fn stale_suspension_cannot_change_a_live_tab() {
        let now = Instant::now();
        let mut state = State::Active;
        assert!(!state.finish(5, true, now));
        assert_eq!(state, State::Active);
        state = State::Suspending(6);
        assert!(!state.finish(5, true, now));
        assert_eq!(state, State::Suspending(6));
        assert!(state.finish(6, false, now));
        assert_eq!(state, State::Warm(now));
        state = State::Suspending(7);
        assert!(state.finish(7, true, now));
        assert_eq!(state, State::Suspended);
    }

    #[test]
    fn only_the_oldest_eligible_background_page_can_sleep() {
        let p = Policy::launch(&["--mode=eco".into()]);
        let start = Instant::now();
        let later = start + Duration::from_secs(5);
        let tabs = [
            State::Active,
            State::Warm(later),
            State::Lazy,
            State::Suspending(6),
            State::Warm(start),
            State::Suspended,
        ];
        let pick = |secs| {
            let now = start + Duration::from_secs(secs);
            p.candidate(tabs.into_iter().enumerate(), now)
        };
        assert_eq!(pick(29), None);
        assert_eq!(pick(30), Some(4));
        assert_eq!(pick(40), Some(4));
        let now = start + Duration::from_secs(299);
        let fewer = tabs[..4].iter().copied().enumerate();
        assert_eq!(p.candidate(fewer, now), None);
        let fast = Policy::launch(&["--mode=performance".into()]);
        assert_eq!(fast.candidate(tabs.into_iter().enumerate(), now), None);
    }

    #[test]
    fn custom_launch_limits_override_the_selected_mode() {
        let custom = Policy::launch(&[
            "--mode=performance".into(),
            "--warm-tabs=0".into(),
            "--idle-seconds=1".into(),
        ]);
        let now = Instant::now();
        let items = [(3, State::Warm(now))];
        let later = now + Duration::from_secs(1);
        assert_eq!(custom.candidate(items.into_iter(), now), None);
        assert_eq!(custom.candidate(items.into_iter(), later), Some(3));
        let normal = Policy::launch(&[]);
        assert_eq!(normal.warm_limit, 6);
        assert_eq!(normal.idle, Duration::from_secs(300));
    }

    #[test]
    fn automatic_pressure_requires_both_readings_and_never_shortens_deadlines() {
        use crate::budget::MIB;
        let mut p = Policy::launch(&[]);
        assert_eq!(p.mode, Mode::Balanced);
        let ram = |available: u64| {
            Some(Physical {
                total: 8192 * MIB as u64,
                available: available * MIB as u64,
            })
        };
        let usage = Some(500 * MIB);
        p.sample(usage, ram(4096));
        assert_eq!(p.target, Some(1024 * MIB));
        assert!(!p.pressure);
        p.sample(usage, ram(1024));
        assert!(p.pressure);
        let now = Instant::now();
        let pick = |p: &Policy, seconds| {
            p.candidate(
                [(3, State::Warm(now))].into_iter(),
                now + Duration::from_secs(seconds),
            )
        };
        assert_eq!(pick(&p, 299), None);
        assert_eq!(pick(&p, 300), Some(3));
        assert_eq!(p.deadline(now), Some(now + Duration::from_secs(1800)));
        p.sample(None, ram(1024));
        assert!(!p.pressure);
        p.sample(usage, ram(1024));
        p.sample(usage, None);
        assert_eq!(p.target, None);
        assert_eq!(pick(&p, 301), None);
        p.sample(usage, ram(1024));
        p.sample(usage, ram(4096));
        assert!(!p.pressure);
    }

    #[test]
    fn every_mode_has_an_explicit_budget_and_custom_limits_can_override_it() {
        for (mode, budget) in [
            ("performance", Budget::Off),
            ("balanced", Budget::Automatic),
            ("eco", Budget::Automatic),
            ("custom", Budget::Automatic),
        ] {
            let mut p = Policy::launch(&[format!("--mode={mode}")]);
            assert_eq!(p.budget, budget);
            p = Policy::launch(&[format!("--mode={mode}"), "--budget-mib=auto".into()]);
            assert_eq!((p.mode, p.budget), (Mode::Custom, Budget::Automatic));
        }
    }

    #[test]
    fn pressure_has_hysteresis_and_requires_resident_data() {
        let mut p = Policy::launch(&["--budget-mib=100".into()]);
        let mib = 1024 * 1024;
        let now = Instant::now();
        let pick = |p: &Policy| {
            let items = [(1, State::Active), (2, State::Warm(now))];
            p.candidate(items.into_iter(), now + Duration::from_secs(301))
        };
        p.sample(Some(100 * mib), None);
        assert_eq!(pick(&p), None);
        p.sample(Some(101 * mib), None);
        assert_eq!(pick(&p), Some(2));
        p.sample(Some(95 * mib), None);
        assert_eq!(pick(&p), Some(2));
        p.sample(Some(90 * mib), None);
        assert_eq!(pick(&p), None);
        p.sample(Some(101 * mib), None);
        p.sample(None, None);
        assert_eq!(pick(&p), None);
        assert_eq!(
            Policy::launch(&["--budget-mib=0".into()]).budget,
            Budget::Off
        );
    }
}
