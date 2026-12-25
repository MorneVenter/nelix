//! Work that runs on several threads and hands over its results in a fixed order.

use std::{collections::BTreeMap, num::NonZeroUsize, thread};

use parking_lot::Mutex;

/// Runs `map` on every item, on several threads, and passes the results to `sink` in the order of
/// the items. Stops early once `sink` returns `false`.
///
/// Each thread gets its own `map` from `new_map`, so it can have buffers.
pub(super) fn map_in_order<T, R, M>(
    items: impl Iterator<Item = T> + Send,
    new_map: impl Fn() -> M,
    sink: impl FnMut(R) -> bool + Send,
) where
    R: Send,
    M: FnMut(T) -> R + Send,
{
    let items = Mutex::new(items.enumerate().fuse());
    let results = Mutex::new(Results {
        next: 0,
        waiting: BTreeMap::new(),
        stopped: false,
        sink,
    });
    // More threads mostly wait for the disk and each other.
    let threads = thread::available_parallelism().map_or(1, NonZeroUsize::get);
    thread::scope(|scope| {
        for _ in 0..threads.min(12) {
            let mut map = new_map();
            let (items, results) = (&items, &results);
            scope.spawn(move || {
                loop {
                    // On its own line, so that the lock isn't held while mapping.
                    let item = items.lock().next();
                    let Some((index, item)) = item else { break };
                    let result = map(item);
                    if !results.lock().add(index, result) {
                        break;
                    }
                }
            });
        }
    });
}

struct Results<R, S> {
    /// The index of the result that `sink` gets next.
    next: usize,
    /// Results that came before an earlier one.
    waiting: BTreeMap<usize, R>,
    stopped: bool,
    sink: S,
}

impl<R, S: FnMut(R) -> bool> Results<R, S> {
    /// Returns whether more results are wanted.
    fn add(&mut self, index: usize, result: R) -> bool {
        self.waiting.insert(index, result);
        while !self.stopped
            && let Some(result) = self.waiting.remove(&self.next)
        {
            self.next += 1;
            self.stopped = !(self.sink)(result);
        }
        !self.stopped
    }
}

#[cfg(test)]
mod test {
    use std::time::Duration;

    use super::*;

    #[test]
    fn results_keep_the_order_of_the_items() {
        let mut results = Vec::new();
        map_in_order(
            0..200u64,
            || {
                |item| {
                    // Later items are often done first.
                    thread::sleep(Duration::from_micros((item * 7919) % 500));
                    item
                }
            },
            |item| {
                results.push(item);
                true
            },
        );
        assert_eq!(results, Vec::from_iter(0..200));
    }

    #[test]
    fn a_result_waits_for_the_ones_before_it() {
        let mut results = Vec::new();
        let mut ordered = Results {
            next: 0,
            waiting: BTreeMap::new(),
            stopped: false,
            sink: |item| {
                results.push(item);
                item != 'c'
            },
        };
        assert!(ordered.add(1, 'b'));
        assert!(ordered.add(3, 'd'));
        assert!(ordered.add(0, 'a'));
        assert!(!ordered.add(2, 'c'));
        assert_eq!(results, ['a', 'b', 'c']);
    }

    #[test]
    fn nothing_more_is_mapped_once_the_sink_stops() {
        let mut count = 0;
        map_in_order(
            0..,
            || |item: usize| item,
            |_| {
                count += 1;
                count < 10
            },
        );
        assert_eq!(count, 10);
    }
}
