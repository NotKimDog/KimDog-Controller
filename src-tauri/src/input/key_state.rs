use std::{
    collections::{HashMap, VecDeque},
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct Pulses {
    pub(super) pending: VecDeque<Duration>,
    deadline: Option<Instant>,
    pub(super) after: Option<Instant>,
}

impl Pulses {
    pub(super) fn advance(&mut self, now: Instant) -> bool {
        if self.deadline.is_some_and(|end| now >= end) {
            self.deadline = None;
            self.after = Some(now + Duration::from_millis(35));
        }
        if self.deadline.is_none() && self.after.is_none_or(|after| now >= after) {
            self.deadline = self.pending.pop_front().map(|delay| now + delay);
        }
        self.deadline.is_some()
    }
}

pub(super) fn enqueue(
    pulses: &mut HashMap<u16, Pulses>,
    keys: impl Iterator<Item = u16>,
    duration: Duration,
    count: usize,
) {
    if count == 0 {
        return;
    }
    for key in keys {
        let pending = &mut pulses.entry(key).or_default().pending;
        pending.extend(std::iter::repeat_n(
            duration,
            count.min(12_usize.saturating_sub(pending.len())),
        ));
    }
}

#[cfg(test)]
#[test]
fn queued_presses_include_a_release_between_taps() {
    let mut pulses = HashMap::new();
    let start = Instant::now();
    enqueue(&mut pulses, [65].into_iter(), Duration::from_millis(40), 2);
    let pulse = pulses.get_mut(&65).unwrap();
    assert!(pulse.advance(start));
    assert!(!pulse.advance(start + Duration::from_millis(40)));
    assert!(!pulse.advance(start + Duration::from_millis(74)));
    assert!(pulse.advance(start + Duration::from_millis(75)));
    assert!(!pulse.advance(start + Duration::from_millis(115)));
}

pub(super) struct Contact {
    pub(super) candidate: bool,
    pub(super) settled: bool,
    pub(super) changed: Instant,
}

impl Contact {
    pub(super) fn settled_change(&mut self, active: bool, now: Instant) -> bool {
        if active != self.candidate {
            self.candidate = active;
            self.changed = now;
        }
        if self.candidate == self.settled
            || now.duration_since(self.changed) < Duration::from_millis(60)
        {
            return false;
        }
        self.settled = self.candidate;
        true
    }
}
