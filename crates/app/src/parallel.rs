//! The same work on many things, on every core. The results come back in
//! the order of the things: how the work was shared is never seen.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Does `work` on each thing.
pub fn each<T: Sync, R: Send>(things: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::with_capacity(things.len()));
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(things.len());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some((index, thing)) = {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    things.get(index).map(|thing| (index, thing))
                } {
                    let result = work(thing);
                    // A poisoned lock means another worker panicked: the
                    // scope passes that on by itself.
                    if let Ok(mut done) = done.lock() {
                        done.push((index, result));
                    }
                }
            });
        }
    });
    let mut done = done
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    done.sort_by_key(|(index, _)| *index);
    done.into_iter().map(|(_, result)| result).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn results_come_back_in_order() {
        let things: Vec<u32> = (0..1000).collect();
        let doubled = super::each(&things, |thing| thing * 2);
        assert!(
            doubled
                .iter()
                .zip(&things)
                .all(|(two, one)| *two == one * 2)
        );
        assert_eq!(super::each(&[] as &[u32], |thing| *thing), [] as [u32; 0]);
    }
}
