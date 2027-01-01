//! Wait only for this window's temporary profile. Never scan other profiles.
use std::time::Duration;

fn retry(mut cleared: impl FnMut() -> bool, mut wait: impl FnMut(Duration)) -> bool {
    // Make the usual fast exit cheap. A busy runtime can retain files for
    // several seconds after COM teardown. Cap total sleep at ten seconds.
    for delay in [100; 10].into_iter().chain([200; 10]).chain([500; 14]) {
        if cleared() {
            return true;
        }
        wait(Duration::from_millis(delay));
    }
    cleared()
}

#[cfg(windows)]
pub fn remove(path: &std::path::Path) -> bool {
    retry(
        || {
            // A disappearing child can make recursive removal report NotFound
            // while the root still exists. Confirm that the root itself is gone.
            let _ = std::fs::remove_dir_all(path);
            matches!(path.try_exists(), Ok(false))
        },
        std::thread::sleep,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    #[test]
    fn a_delayed_runtime_release_is_retried_without_delaying_normal_exits() {
        let time = Cell::new(Duration::ZERO);
        assert!(retry(|| true, |_| panic!("already gone")));
        assert!(retry(
            || time.get() >= Duration::from_millis(3400),
            |delay| time.set(time.get() + delay)
        ));
        assert!(time.get() < Duration::from_secs(5));
    }

    #[test]
    fn a_permanent_lock_is_reported_within_a_bounded_wait() {
        let mut elapsed = Duration::ZERO;
        assert!(!retry(|| false, |delay| elapsed += delay));
        assert!(elapsed <= Duration::from_secs(10));
    }

    #[cfg(windows)]
    #[test]
    fn a_real_windows_handle_can_outlive_the_old_timeout() {
        use std::{fs, os::windows::fs::OpenOptionsExt};
        let dir = std::env::temp_dir().join(format!(
            "TeaTab-test-cleanup-{}-{:?}",
            std::process::id(),
            unsafe { windows::Win32::System::Com::CoCreateGuid().unwrap() }
        ));
        fs::create_dir(&dir).unwrap();
        let lock = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .share_mode(0)
            .open(dir.join("held"))
            .unwrap();
        assert!(fs::remove_dir_all(&dir).is_err());
        let release = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(3400));
            drop(lock);
        });
        let removed = remove(&dir);
        release.join().unwrap();
        assert!(removed && !dir.try_exists().unwrap());
    }
}
