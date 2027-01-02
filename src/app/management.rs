//! Manual requests bypass the idle timer, never WebView2 confirmation or
//! inspection. Each asynchronous step is tied to one existing controller.
use super::{App, State, Tab, memory, trace_state};
use crate::{metrics::Savings, navigation};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};
use windows::Win32::{
    System::SystemInformation::GetTickCount64,
    UI::{
        Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
        WindowsAndMessaging::GetForegroundWindow,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Suspend,
    Unload,
    Resume,
    Protect,
    All,
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Target {
    id: u64,
    view: u64,
    state: State,
    protected: bool,
    site_protected: bool,
    loading: bool,
}

impl Target {
    pub(super) fn from(tab: &Tab) -> Self {
        Self {
            id: tab.id,
            view: tab.view_id,
            state: tab.state,
            protected: tab.protected,
            site_protected: tab.site_protected,
            loading: tab.loading,
        }
    }
    fn same_view(&self, tab: &Tab) -> bool {
        self.id == tab.id && self.view != 0 && self.view == tab.view_id
    }
    fn matches(&self, tab: &Tab) -> bool {
        self.same_view(tab)
            && self.state == tab.state
            && self.protected == tab.protected
            && self.site_protected == tab.site_protected
            && self.loading == tab.loading
    }
}

impl Tab {
    pub(super) fn can_suspend(&self, now: Instant) -> bool {
        self.eligible(now)
            && self.view_id != 0
            && self.page.is_some()
            && self.restore.is_none()
            && self.probe.is_none()
    }

    fn unload_state(&self, now: Instant) -> bool {
        (self.eligible(now) || self.state == State::Suspended)
            && self.inactive()
            && self.probe.is_none()
            && self.restore.is_none()
            && !self.back
            && !self.forward
            && self.cooldown.is_none_or(|until| now >= until)
            && navigation::allowed(&self.url)
    }

    pub(super) fn can_request_unload(&self, now: Instant) -> bool {
        self.unload_state(now)
            && self.view_id != 0
            && self
                .page
                .as_ref()
                .is_some_and(|p| p.unload_candidate(&self.url))
    }

    pub(super) fn asleep(&self) -> bool {
        matches!(
            self.state,
            State::Suspending(_) | State::Suspended | State::Waking(_)
        )
    }

    pub(super) fn can_resume(&self) -> bool {
        self.asleep() && self.page.is_some() && self.view_id != 0 && self.error.is_none()
    }

    fn resume_in_background(&mut self) {
        if !self.can_resume() {
            return;
        }
        self.cancel_probe();
        self.suspended_since = None;
        self.wake_hidden();
    }

    pub(super) fn toggle_protection(&mut self) {
        self.protected = !self.protected;
        if self.protected {
            self.resume_in_background();
        }
    }
}

#[derive(Clone, Copy)]
enum Phase {
    Suspend(u64, Instant),
    Inspect(u64),
}

struct Job {
    queue: VecDeque<Target>,
    pending: Option<(Target, Phase)>,
    bulk: bool,
    unload: bool,
    total: usize,
    done: usize,
    before: Option<usize>,
}

#[derive(Default)]
pub(super) struct Management {
    job: Option<Job>,
    pub(super) notice: String,
    pub(super) savings: Savings,
}

impl Management {
    pub(super) fn busy(&self) -> bool {
        self.job.is_some()
    }
}

fn on_time(start: Instant, now: Instant) -> bool {
    now.duration_since(start) < Duration::from_secs(10)
}

impl App {
    // Observe timing only, and only for a continuous period of foreground
    // ownership. Never read keys, pointer positions or other windows' titles.
    pub(super) fn sample_interaction(&mut self) {
        let Some(started) = self.foreground_since else {
            return;
        };
        unsafe {
            if GetForegroundWindow() != self.hwnd {
                return;
            }
            let mut info = LASTINPUTINFO {
                cbSize: size_of::<LASTINPUTINFO>() as u32,
                ..Default::default()
            };
            if !GetLastInputInfo(&mut info).as_bool() {
                return;
            }
            let now = Instant::now();
            let age = (GetTickCount64() as u32).wrapping_sub(info.dwTime);
            let Some(input) = now.checked_sub(Duration::from_millis(age as u64)) else {
                return;
            };
            if input >= started
                && let Some(tab) = self.tabs.get_mut(self.active)
            {
                tab.interacted = Some(tab.interacted.map_or(input, |last| last.max(input)));
            }
        }
    }

    fn retained(&mut self, target: Target, phase: Phase) {
        let Some(tab) = self.tabs.iter_mut().find(|t| target.same_view(t)) else {
            return;
        };
        match phase {
            Phase::Suspend(ticket, _) if tab.state == State::Suspending(ticket) => {
                tab.resume_in_background();
                tab.retry_after = Some(Instant::now() + Duration::from_secs(60));
            }
            Phase::Inspect(ticket) if tab.probe.is_some_and(|p| p.ticket == ticket) => {
                tab.cancel_probe()
            }
            _ => (),
        }
        // A refused unload must not leave a previously awake form frozen.
        if matches!(target.state, State::Warm(_)) && tab.state == State::Suspended {
            tab.resume_in_background();
        }
        self.dirty = true;
    }

    pub(super) fn stop_management(&mut self) {
        if let Some(job) = self.management.job.take() {
            if let Some((target, phase)) = job.pending {
                self.retained(target, phase);
            }
            self.management.notice = format!("Stopped. Completed {} of {}.", job.done, job.total);
            if job.unload && job.done > 0 {
                self.management.savings.released(job.before, Instant::now());
            }
        }
    }

    pub(super) fn manage(
        &mut self,
        cmd: Command,
        id: u64,
        revision: isize,
    ) -> windows::core::Result<()> {
        let Some(monitor) = self.monitor.as_ref() else {
            return Ok(());
        };
        if cmd == Command::Stop {
            self.stop_management();
            return Ok(());
        }
        let now = Instant::now();
        if !monitor.current(revision) {
            self.management.notice = "The tab list changed. Check your selection.".into();
            return Ok(());
        }
        if cmd != Command::All {
            let Some(i) = self.tabs.iter().position(|tab| tab.id == id) else {
                return Ok(());
            };
            let tab = &mut self.tabs[i];
            if monitor.displayed(id) != Some(Target::from(tab)) {
                self.management.notice = "The tab changed. Select it again.".into();
                return Ok(());
            }
            if cmd == Command::Protect {
                tab.toggle_protection();
                self.management.notice = if tab.protected {
                    "Tab protection enabled."
                } else if tab.site_protected {
                    "Site protection is still active."
                } else {
                    "Tab protection removed."
                }
                .into();
                self.dirty = true;
                return Ok(());
            }
            if cmd == Command::Resume {
                if i != self.active && tab.can_resume() {
                    tab.resume_in_background();
                    self.management.notice = if tab.asleep() {
                        "Waiting for WebView2 to resume."
                    } else {
                        "Tab resumed in the background."
                    }
                    .into();
                    self.dirty = true;
                } else if matches!(tab.state, State::Unloaded(_)) {
                    self.stop_management();
                    self.monitor = None;
                    self.user_select(i)?;
                }
                return Ok(());
            }
        }
        if self.management.busy() {
            return Ok(());
        }
        let bulk = cmd == Command::All;
        let unload = cmd != Command::Suspend;
        let queue: VecDeque<_> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(i, t)| {
                *i != self.active
                    && (bulk || t.id == id)
                    && (if unload {
                        t.can_request_unload(now)
                    } else {
                        t.can_suspend(now)
                    })
            })
            .map(|(_, t)| Target::from(t))
            .collect();
        let total = queue.len();
        if total == 0 {
            self.management.notice = "No eligible background tabs.".into();
            return Ok(());
        }
        // Take a baseline at the request, not at some earlier toolbar update.
        let before = if unload {
            memory::measure(false).and_then(|s| s.resident)
        } else {
            None
        };
        self.management.job = Some(Job {
            queue,
            pending: None,
            bulk,
            unload,
            total,
            done: 0,
            before,
        });
        self.management.notice = if unload {
            "Checking tabs before unloading..."
        } else {
            "Suspending tab..."
        }
        .into();
        Ok(())
    }

    // Called only by the owning event loop. The next item starts after the
    // current ticket resolves, is revoked, or reaches its deadline.
    pub(super) fn advance_management(&mut self) {
        let Some(mut job) = self.management.job.take() else {
            return;
        };
        let now = Instant::now();
        if let Some((target, phase)) = job.pending {
            let index = self.tabs.iter().position(|t| t.id == target.id);
            let mut complete = false;
            if let Some(i) = index
                && i != self.active
            {
                let tab = &self.tabs[i];
                match phase {
                    Phase::Suspend(ticket, started)
                        if target.same_view(tab)
                            && tab.state == State::Suspending(ticket)
                            && on_time(started, now) =>
                    {
                        self.management.job = Some(job);
                        return;
                    }
                    Phase::Suspend(_, started)
                        if target.same_view(tab)
                            && tab.state == State::Suspended
                            && on_time(started, now) =>
                    {
                        if !job.unload {
                            complete = true;
                        } else if let Some(ticket) = self.inspect_for_release(i) {
                            job.pending = Some((target, Phase::Inspect(ticket)));
                            self.management.job = Some(job);
                            return;
                        }
                    }
                    Phase::Inspect(ticket)
                        if tab.current_probe(target.view, ticket, now).is_some() =>
                    {
                        self.management.job = Some(job);
                        return;
                    }
                    Phase::Inspect(_) if matches!(tab.state, State::Unloaded(_)) => complete = true,
                    _ => (),
                }
            }
            if complete {
                job.done += 1;
            } else {
                self.retained(target, phase);
            }
            job.pending = None;
        }
        while let Some(target) = job.queue.pop_front() {
            let Some(i) = self.tabs.iter().position(|t| t.id == target.id) else {
                continue;
            };
            let tab = &self.tabs[i];
            if i == self.active
                || !target.matches(tab)
                || (job.unload && !tab.can_request_unload(now))
            {
                continue;
            }
            let phase = if tab.state == State::Suspended && job.unload {
                self.inspect_for_release(i).map(Phase::Inspect)
            } else if tab.can_suspend(now) {
                self.request_suspend(i, now)
                    .map(|ticket| Phase::Suspend(ticket, now))
            } else {
                None
            };
            if let Some(phase) = phase {
                job.pending = Some((target, phase));
                if job.bulk {
                    self.management.notice = format!(
                        "Checking {} of {} eligible tabs. Unloaded {}.",
                        job.total - job.queue.len(),
                        job.total,
                        job.done
                    );
                }
                self.management.job = Some(job);
                self.dirty = true;
                return;
            }
        }
        if job.unload && job.done > 0 {
            self.management.savings.released(job.before, now);
        }
        self.management.notice = if job.bulk {
            format!(
                "Unloaded {} of {} candidates. Skipped unsafe or changed tabs.",
                job.done, job.total
            )
        } else if job.done == 0 {
            "Tab kept. Activity, navigation or page state prevented this action.".into()
        } else if job.unload {
            "Tab unloaded. Select it to restore the page.".into()
        } else {
            "Tab suspended.".into()
        };
        trace_state(0, "task manager operation complete");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queued_work_cannot_follow_a_reused_slot_or_revisited_tab() {
        let mut tab = Tab {
            id: 5,
            view_id: 8,
            state: State::Warm(Instant::now()),
            ..Default::default()
        };
        let job = Target::from(&tab);
        assert!(job.matches(&tab));
        tab.id += 1;
        assert!(!job.matches(&tab));
        tab.id = 5;
        tab.view_id += 1;
        assert!(!job.matches(&tab));
        tab.view_id = 8;
        tab.state = State::Active;
        assert!(!job.matches(&tab));
        tab.state = State::Warm(Instant::now() + Duration::from_secs(2));
        assert!(!job.matches(&tab));
    }

    #[test]
    fn a_late_confirmation_or_a_crash_cannot_advance_a_command() {
        let now = Instant::now();
        assert!(on_time(now, now));
        assert!(!on_time(now, now + Duration::from_secs(10)));
        let mut tab = Tab {
            state: State::Suspended,
            view_id: 4,
            ..Default::default()
        };
        let target = Target::from(&tab);
        tab.unavailable("failed".into());
        assert!(!target.matches(&tab));
        assert!(!tab.can_resume());
    }

    #[test]
    fn manual_unload_cannot_override_existing_vetoes() {
        let now = Instant::now();
        let mut tab = Tab {
            state: State::Warm(now),
            url: "https://example.org/".into(),
            ..Default::default()
        };
        assert!(tab.unload_state(now));
        tab.toggle_protection();
        assert!(!tab.unload_state(now));
        tab.toggle_protection();
        tab.cooldown = Some(now + Duration::from_secs(1));
        assert!(!tab.unload_state(now));
        tab.cooldown = None;
        tab.back = true;
        assert!(!tab.unload_state(now));
        tab.back = false;
        for state in [
            State::Active,
            State::Lazy,
            State::Unloaded(Default::default()),
            State::Suspending(1),
            State::Waking(now),
        ] {
            tab.state = state;
            assert!(!tab.unload_state(now));
        }
        tab.state = State::Suspended;
        assert!(tab.unload_state(now));
        tab.toggle_protection();
        assert!(!tab.can_resume());
        assert!(!tab.unload_state(now));
    }
}
