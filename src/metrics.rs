//! CPU time comes from the same process handles used for memory accounting.
use std::time::Duration;

#[derive(Clone, Copy)]
pub struct Process {
    pub pid: u32,
    pub created: u64,
    pub ticks: u64,
    #[cfg(windows)]
    pub resident: Option<usize>,
}

// Both samples are sorted by PID. A PID alone does not identify a process.
pub fn cpu_percent(
    previous: &[Process],
    current: &[Process],
    elapsed: Duration,
    logical: u32,
) -> Option<f64> {
    if current.is_empty()
        || previous.len() != current.len()
        || logical == 0
        || elapsed < Duration::from_millis(250)
    {
        return None;
    }
    let mut busy = 0_u64;
    for (old, new) in previous.iter().zip(current) {
        if old.pid != new.pid || old.created != new.created {
            return None;
        }
        busy = busy.checked_add(new.ticks.checked_sub(old.ticks)?)?;
    }
    // GetProcessTimes reports the sum of user and kernel time in 100 ns units.
    let usage = busy as f64 / (elapsed.as_secs_f64() * 100_000.0 * f64::from(logical));
    (usage <= 100.0).then_some(usage)
}

/// A change observed around a completed unload is not a per-tab attribution.
#[derive(Default)]
pub enum Savings {
    #[default]
    Unknown,
    Waiting {
        baseline: usize,
        after: std::time::Instant,
    },
    Delta(i128),
}

impl Savings {
    pub fn released(&mut self, before: Option<usize>, now: std::time::Instant) {
        *self = match before {
            Some(baseline) => Self::Waiting {
                baseline,
                after: now + Duration::from_secs(1),
            },
            None => Self::Unknown,
        };
    }

    pub fn sample(&mut self, resident: Option<usize>, now: std::time::Instant) {
        if let Self::Waiting { baseline, after } = *self
            && now >= after
        {
            *self = match resident {
                Some(value) if now.duration_since(after) < Duration::from_secs(8) => {
                    Self::Delta(baseline as i128 - value as i128)
                }
                _ => Self::Unknown,
            }
        }
    }

    pub fn label(&self) -> String {
        match *self {
            Self::Unknown => "Unavailable".into(),
            Self::Waiting { .. } => "Measuring...".into(),
            Self::Delta(n) if n.abs() < 52429 => "No change".into(),
            Self::Delta(n) => format!(
                "{:.1} MiB {}",
                n.abs() as f64 / 1048576.,
                if n > 0 { "less" } else { "more" }
            ),
        }
    }
}

pub fn age(since: Option<std::time::Instant>, now: std::time::Instant) -> String {
    let Some(since) = since else {
        return "None".into();
    };
    let seconds = now.saturating_duration_since(since).as_secs();
    match seconds {
        0..=59 => format!("{seconds}s"),
        60..=3599 => format!("{}m {:02}s", seconds / 60, seconds % 60),
        3600..=86399 => format!("{}h {:02}m", seconds / 3600, seconds / 60 % 60),
        _ => format!("{}d {:02}h", seconds / 86400, seconds / 3600 % 24),
    }
}

// A process can lose a second owner while WebView2 prepares a reply.
pub fn stable_owners(sample: &[(u64, u32)], reply: &[(u64, u32)]) -> bool {
    let mut seen = std::collections::HashSet::new();
    sample == reply
        && sample
            .iter()
            .all(|&(view, id)| view != 0 && id != 0 && seen.insert(id))
}

/// One renderer with one associated main frame is only an estimate for
/// that frame. Do not divide a shared process or add its bytes to every tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renderer {
    Exclusive(usize),
    Shared,
    Unknown,
}

pub fn classify(frame: u32, renderers: &[(Vec<u32>, Option<usize>)]) -> Renderer {
    let mut matching = renderers
        .iter()
        .filter(|(frames, _)| frames.contains(&frame));
    let Some((frames, bytes)) = matching.next() else {
        return Renderer::Unknown;
    };
    if matching.next().is_some() {
        return Renderer::Unknown;
    }
    if frames.len() != 1 {
        return Renderer::Shared;
    }
    bytes.map_or(Renderer::Unknown, Renderer::Exclusive)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn process(pid: u32, created: u64, ticks: u64) -> Process {
        Process {
            pid,
            created,
            ticks,
            #[cfg(windows)]
            resident: None,
        }
    }

    #[test]
    fn cpu_follows_elapsed_time_and_processor_capacity() {
        let before = [process(7, 1, 2), process(9, 2, 50)];
        let after = [process(7, 1, 5_000_002), process(9, 2, 15_000_050)];
        let interval = Duration::from_secs(2);
        assert_eq!(cpu_percent(&before, &after, interval, 4), Some(25.0));
        assert_eq!(cpu_percent(&before, &after, interval, 1), Some(100.0));
        assert_eq!(cpu_percent(&before, &before, interval, 4), Some(0.0));
        assert_eq!(cpu_percent(&before, &after, interval, 0), None);
        assert_eq!(
            cpu_percent(&before, &after, Duration::from_secs(1), 1),
            None
        );
        assert_eq!(
            cpu_percent(&before, &before, Duration::from_millis(10), 1),
            None
        );
    }

    #[test]
    fn cpu_rejects_partial_recycled_or_inconsistent_process_sets() {
        let first = process(7, 3, 50);
        let other = process(9, 5, 60);
        let interval = Duration::from_secs(2);
        for replacement in [process(7, 4, 60), process(4, 3, 60), process(7, 3, 49)] {
            assert_eq!(cpu_percent(&[first], &[replacement], interval, 1), None);
        }
        assert_eq!(cpu_percent(&[], &[], interval, 2), None);
        assert_eq!(cpu_percent(&[first], &[first, other], interval, 2), None);
        assert_eq!(cpu_percent(&[first, other], &[first], interval, 2), None);
    }
}

#[cfg(test)]
mod monitor_tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn savings_preserve_growth_and_missing_samples() {
        let now = Instant::now();
        let later = now + Duration::from_secs(2);
        let mut change = Savings::default();
        change.released(Some(5 << 20), now);
        change.sample(Some(1 << 20), now);
        assert_eq!(change.label(), "Measuring...");
        change.sample(Some(3 << 20), later);
        assert_eq!(change.label(), "2.0 MiB less");
        change.released(Some(3 << 20), now);
        change.sample(Some(4 << 20), later);
        assert_eq!(change.label(), "1.0 MiB more");
        change.released(Some(3 << 20), now);
        change.sample(None, later);
        assert_eq!(change.label(), "Unavailable");
        change.released(None, now);
        change.sample(Some(3), later);
        assert_eq!(change.label(), "Unavailable");
        change.released(Some(3 << 20), now);
        change.sample(Some(2 << 20), later + Duration::from_secs(10));
        assert_eq!(change.label(), "Unavailable");
    }

    #[test]
    fn idle_time_does_not_invent_a_visit() {
        let now = Instant::now();
        assert_eq!(age(None, now), "None");
        for (n, label) in [
            (0, "0s"),
            (59, "59s"),
            (62, "1m 02s"),
            (3662, "1h 01m"),
            (90000, "1d 01h"),
        ] {
            assert_eq!(age(Some(now), now + Duration::from_secs(n)), label);
        }
    }

    #[test]
    fn changing_or_ambiguous_frame_owners_discard_the_entire_sample() {
        let both = [(5, 11), (7, 12)];
        assert!(stable_owners(&both, &both));
        assert!(!stable_owners(&both, &both[..1]));
        assert!(!stable_owners(&both[..1], &both));
        assert!(!stable_owners(&both, &[(5, 11), (8, 12)]));
        for bad in [[(5, 11), (7, 11)], [(5, 0), (7, 12)]] {
            assert!(!stable_owners(&bad, &bad));
        }
    }

    #[test]
    fn renderer_attribution_requires_one_unambiguous_owner() {
        let samples = [
            (vec![11], Some(123)),
            (vec![14, 17], Some(50)),
            (vec![22], None),
        ];
        assert_eq!(classify(11, &samples), Renderer::Exclusive(123));
        assert_eq!(classify(14, &samples), Renderer::Shared);
        assert_eq!(classify(17, &samples), Renderer::Shared);
        assert_eq!(classify(22, &samples), Renderer::Unknown);
        assert_eq!(classify(42, &samples), Renderer::Unknown);
        assert_eq!(
            classify(3, &[(vec![3], Some(42)), (vec![3], Some(44))]),
            Renderer::Unknown
        );
    }
}
