//! How long something is waited for before it is tried again, and how long somebody who was refused is not heard.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::time::{Duration, Instant};

/// The first wait after somebody was refused. constant: the least wait of the code rules, which the most one limits.
const FIRST: Duration = Duration::from_secs(1); // constant: see above
/// So many addresses are remembered at most. constant: more than a home has, and nothing to hold.
const REMEMBERED: usize = 64;
/// After so many times its longest wait without a try, an address is forgotten. constant: a day of mistakes starts anew.
const FORGOTTEN: u32 = 10;

/// The wait after so many failures in a row, the first one counted as 1: twice as long each time, up to the most.
#[must_use]
pub fn grown(first: Duration, most: Duration, failures: u32) -> Duration {
    let times = 1_u32
        .checked_shl(failures.saturating_sub(1))
        .unwrap_or(u32::MAX);
    first.saturating_mul(times).min(most)
}

/// A wait spread by chance over its whole length, so that two that failed together do not try together again. It is
/// never shorter than the least.
#[must_use]
pub fn spread(wait: Duration, least: Duration, chance: u64) -> Duration {
    let most = u64::try_from(wait.as_millis()).unwrap_or(u64::MAX);
    Duration::from_millis(chance % most.saturating_add(1)).max(least)
}

#[derive(Debug, Clone, Copy)]
struct Refused {
    times: u32,
    until: Instant,
    last: Instant,
}

/// Who was refused, and until when they are not heard.
#[derive(Debug, Default)]
pub struct Refusals(BTreeMap<IpAddr, Refused>);

impl Refusals {
    /// Whether an address is heard now.
    #[must_use]
    pub fn hears(&self, from: IpAddr, now: Instant) -> bool {
        self.0.get(&from).is_none_or(|one| now >= one.until)
    }

    /// Notes that one was refused. Answers how long it is not heard.
    pub fn note(&mut self, from: IpAddr, most: Duration, now: Instant) -> Duration {
        self.0
            .retain(|_, one| now.saturating_duration_since(one.last) < most * FORGOTTEN);
        if self.0.len() >= REMEMBERED && !self.0.contains_key(&from) {
            let oldest = self.0.iter().min_by_key(|(_, one)| one.last);
            if let Some(oldest) = oldest.map(|(from, _)| *from) {
                self.0.remove(&oldest);
            }
        }
        let one = self.0.entry(from).or_insert(Refused {
            times: 0,
            until: now,
            last: now,
        });
        one.times = one.times.saturating_add(1);
        let wait = grown(FIRST, most, one.times);
        (one.until, one.last) = (now + wait, now);
        wait
    }

    /// Forgets one, which was let in.
    pub fn forget(&mut self, from: IpAddr) {
        self.0.remove(&from);
    }
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;
    use std::time::{Duration, Instant};

    use super::{Refusals, grown, spread};

    const fn secs(count: u64) -> Duration {
        Duration::from_secs(count)
    }

    #[test]
    fn a_wait_grows_twofold_up_to_the_most() {
        let waits = [1, 2, 3, 4, 5, 6, 99].map(|failures| grown(secs(30), secs(300), failures));
        assert_eq!(waits, [30, 60, 120, 240, 300, 300, 300].map(secs));
    }

    #[test]
    fn a_wait_is_spread_by_chance_and_never_below_the_least() {
        assert_eq!(spread(secs(30), secs(1), 0), secs(1));
        assert_eq!(
            spread(secs(30), secs(1), 12_345),
            Duration::from_millis(12_345)
        );
        assert_eq!(spread(secs(30), secs(1), 30_001), secs(1));
        assert_eq!(spread(secs(30), secs(1), 30_000), secs(30));
    }

    #[test]
    fn who_was_refused_is_not_heard_for_longer_each_time() {
        let from: IpAddr = [10, 0, 0, 2].into();
        let mut refusals = Refusals::default();
        let mut now = Instant::now();
        for wait in [1, 2, 4, 8, 16, 32, 60, 60] {
            assert!(refusals.hears(from, now));
            assert_eq!(refusals.note(from, secs(60), now), secs(wait));
            assert!(!refusals.hears(from, now + secs(wait) - Duration::from_millis(1)));
            now += secs(wait);
        }
        assert!(refusals.hears([10, 0, 0, 3].into(), now));
        refusals.forget(from);
        assert_eq!(refusals.note(from, secs(60), now), secs(1));
        // Ten of the longest waits later it begins anew.
        assert_eq!(refusals.note(from, secs(60), now + secs(599)), secs(2));
        assert_eq!(
            refusals.note(from, secs(60), now + secs(599 + 600)),
            secs(1)
        );
    }

    #[test]
    fn no_more_than_64_are_remembered_and_the_oldest_goes() {
        let mut refusals = Refusals::default();
        let now = Instant::now();
        for last in 0..65_u8 {
            refusals.note([10, 0, 0, last].into(), secs(60), now + secs(last.into()));
        }
        assert_eq!(refusals.0.len(), 64);
        assert!(!refusals.0.contains_key(&IpAddr::from([10, 0, 0, 0])));
    }
}
