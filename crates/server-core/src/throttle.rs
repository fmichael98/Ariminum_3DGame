//! Who keeps typing wrong passwords waits.

use std::collections::HashMap;
use std::net::IpAddr;
use std::time::Duration;

/// Addresses remembered at most, or whoever has many could fill the memory.
const MOST_ADDRESSES: usize = 10_000;

/// Who typed a wrong password, how many times, and when the last.
#[derive(Debug, Default)]
pub struct Throttle(HashMap<IpAddr, (u32, u64)>);

impl Throttle {
    /// Whether who is at an address has to wait.
    pub fn is_locked(&mut self, from: IpAddr, now: u64, most: u32, lock: Duration) -> bool {
        self.0
            .retain(|_, (_, last)| now.saturating_sub(*last) < lock.as_secs());
        self.0.get(&from).is_some_and(|(fails, _)| *fails >= most)
    }

    /// One more wrong password.
    pub fn fail(&mut self, from: IpAddr, now: u64) {
        if self.0.len() < MOST_ADDRESSES || self.0.contains_key(&from) {
            let (fails, last) = self.0.entry(from).or_default();
            *fails += 1;
            *last = now;
        }
    }

    /// The right one: all is forgotten.
    pub fn forget(&mut self, from: IpAddr) {
        self.0.remove(&from);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_keeps_trying_waits() {
        let (one, other) = (IpAddr::from([10, 0, 0, 5]), IpAddr::from([10, 0, 0, 6]));
        let lock = Duration::from_secs(60);
        let mut throttle = Throttle::default();
        for now in 0..5 {
            assert!(!throttle.is_locked(one, now, 5, lock));
            throttle.fail(one, now);
        }
        assert!(throttle.is_locked(one, 10, 5, lock));
        assert!(!throttle.is_locked(other, 10, 5, lock));
        assert!(!throttle.is_locked(one, 64, 5, lock), "the time is over");
        throttle.fail(one, 70);
        throttle.forget(one);
        assert!(!throttle.is_locked(one, 71, 1, lock));
    }
}
