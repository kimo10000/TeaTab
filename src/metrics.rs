//! CPU time comes from the same process handles used for memory accounting.
use std::time::Duration;

#[derive(Clone, Copy)]
pub struct Process {
    pub pid: u32,
    pub created: u64,
    pub ticks: u64,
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

#[cfg(test)]
mod tests {
    use super::*;
    fn process(pid: u32, created: u64, ticks: u64) -> Process {
        Process {
            pid,
            created,
            ticks,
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
