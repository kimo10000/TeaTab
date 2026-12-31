//! Tab policy is independent of COM. Only the UI thread owns the views.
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
    Unloaded(Position),
}

impl State {
    pub fn hide(&mut self, now: Instant) {
        if *self == Self::Active {
            *self = Self::Warm(now);
        }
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

#[derive(Clone, Copy, Debug)]
pub struct Policy {
    warm_limit: usize,
    idle: Duration,
    unload: Option<Duration>,
    budget: Option<usize>,
    pressure: bool,
}

impl Policy {
    pub fn launch(args: &[String]) -> Self {
        let option = |name: &str| args.iter().find_map(|v| v.strip_prefix(name));
        let (limit, seconds, unload) = match option("--mode=") {
            Some("performance") => (usize::MAX, 300, 0),
            Some("eco") => (1, 30, 300),
            _ => (6, 300, 1800),
        };
        let unload = option("--unload-seconds=").map_or(unload, |v| v.parse::<u64>().unwrap_or(0));
        let warm = option("--warm-tabs=").and_then(|v| v.parse().ok());
        let idle = option("--idle-seconds=").and_then(|v| v.parse::<u64>().ok());
        let budget = option("--budget-mib=")
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|&mib| mib > 0)
            .and_then(|mib| mib.checked_mul(1024 * 1024));
        Self {
            warm_limit: warm.unwrap_or(limit),
            idle: Duration::from_secs(idle.unwrap_or(seconds).max(1)),
            unload: (unload > 0).then(|| Duration::from_secs(unload)),
            budget,
            pressure: false,
        }
    }

    pub fn monitors_activity(&self) -> bool {
        self.unload.is_some()
    }

    pub fn deadline(&self, since: Instant) -> Option<Instant> {
        since.checked_add(self.unload?)
    }

    // Only a complete private working set can trigger the optional soft budget.
    pub fn sample(&mut self, resident: Option<usize>) {
        self.pressure = match (self.budget, resident) {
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
        assert!(balanced.monitors_activity());
        assert_eq!(
            balanced.deadline(start),
            Some(start + Duration::from_secs(1800))
        );
        assert_eq!(eco.deadline(start), Some(start + Duration::from_secs(300)));
        assert_eq!(performance.deadline(start), None);
        assert!(!config("--unload-seconds=0").monitors_activity());
        assert!(!config("--unload-seconds=-3").monitors_activity());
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
    fn pressure_has_hysteresis_and_requires_resident_data() {
        let mut p = Policy::launch(&["--budget-mib=100".into()]);
        let mib = 1024 * 1024;
        let now = Instant::now();
        let pick = |p: &Policy| {
            let items = [(1, State::Active), (2, State::Warm(now))];
            p.candidate(items.into_iter(), now + Duration::from_secs(301))
        };
        p.sample(Some(100 * mib));
        assert_eq!(pick(&p), None);
        p.sample(Some(101 * mib));
        assert_eq!(pick(&p), Some(2));
        p.sample(Some(95 * mib));
        assert_eq!(pick(&p), Some(2));
        p.sample(Some(90 * mib));
        assert_eq!(pick(&p), None);
        p.sample(Some(101 * mib));
        p.sample(None);
        assert_eq!(pick(&p), None);
        assert_eq!(Policy::launch(&["--budget-mib=0".into()]).budget, None);
    }
}
