//! A bounded, window-local experiment. Both simulations have one foreground
//! and two background slots. Neither one touches a WebView or starts a load.
use std::collections::VecDeque;

const HISTORY: usize = 128;
const WARM: usize = 2;

#[derive(Default)]
pub struct Trial {
    recent: VecDeque<(u64, u64)>,
    lru: Vec<u64>,
    predicted: Vec<u64>,
    pub switches: u64,
    pub lru_hits: u64,
    pub predicted_hits: u64,
}

fn visit(slots: &mut Vec<u64>, id: u64, weight: impl Fn(u64) -> usize) -> bool {
    let hit = slots.contains(&id);
    slots.retain(|&item| item != id);
    if slots.len() > WARM {
        // Ties evict the least recently selected page. Never prefetch.
        let victim = (0..slots.len()).min_by_key(|&i| weight(slots[i])).unwrap();
        slots.remove(victim);
    }
    slots.push(id);
    hit
}

impl Trial {
    pub fn switch(&mut self, from: u64, to: u64) {
        if from == to {
            return;
        }
        if self.lru.last() != Some(&from) {
            // A new tab or automatic selection broke the sequence.
            self.lru.clear();
            self.predicted.clear();
            self.lru.push(from);
            self.predicted.push(from);
        }
        self.switches += 1;
        self.lru_hits += u64::from(visit(&mut self.lru, to, |_| 0));
        self.predicted_hits += u64::from(visit(&mut self.predicted, to, |dest| {
            self.recent
                .iter()
                .filter(|&&edge| edge == (to, dest))
                .count()
        }));
        if self.recent.len() == HISTORY {
            self.recent.pop_front();
        }
        self.recent.push_back((from, to));
    }

    pub fn forget(&mut self, id: u64) {
        self.recent.retain(|&(a, b)| a != id && b != id);
        self.lru.retain(|&t| t != id);
        self.predicted.retain(|&t| t != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(path: &[u64]) -> Trial {
        let mut t = Trial::default();
        for pair in path.windows(2) {
            t.switch(pair[0], pair[1]);
        }
        t
    }
    #[test]
    fn cold_predictions_tie_lru_and_never_prefetch() {
        let mut t = run(&[1, 2, 3, 4, 4]);
        assert_eq!(t.switches, 3);
        assert_eq!(t.lru_hits, 0);
        assert_eq!(t.predicted_hits, 0);
        assert_eq!(t.predicted, vec![2, 3, 4]);
        t.switch(8, 3);
        assert_eq!(t.predicted_hits, 0);
        assert_eq!(t.lru, vec![8, 3]);
    }
    #[test]
    fn the_same_trace_can_favor_either_policy() {
        let t = run(&[1, 2, 3, 4, 1, 2]);
        assert_eq!((t.lru_hits, t.predicted_hits), (0, 1));
        let t = run(&[1, 2, 3, 4, 1, 3]);
        assert_eq!((t.lru_hits, t.predicted_hits), (1, 0));
    }
    #[test]
    fn the_window_forgets_old_transitions_and_closed_tabs() {
        let mut t = run(&[1, 2, 3]);
        for n in 3..300 {
            t.switch(n, n + 1);
        }
        assert_eq!(t.recent.len(), HISTORY);
        assert_eq!(t.recent.front(), Some(&(172, 173)));
        t.forget(299);
        assert!(!t.recent.iter().any(|&(a, b)| a == 299 || b == 299));
        assert!(!t.lru.contains(&299) && !t.predicted.contains(&299));
    }
}
