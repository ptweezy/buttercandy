//! Work that a few threads share.

use std::sync::atomic::{AtomicUsize, Ordering};

/// What `make` makes of each number below `n`, in their order. Up to `threads`
/// of them are made at once, one of those on this thread: where the system has
/// no other to give, it makes them all.
pub fn share<T: Send>(n: usize, threads: usize, make: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut made = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= n {
                return made;
            }
            made.push((i, make(i)));
        }
    };
    let mut made = std::thread::scope(|s| {
        let another = |_| {
            std::thread::Builder::new()
                .name("crew".into())
                .spawn_scoped(s, work)
                .ok()
        };
        let others: Vec<_> = (1..threads.min(n)).map_while(another).collect();
        let mut made = work();
        for other in others {
            made.extend(other.join().unwrap_or_else(|e| std::panic::resume_unwind(e)));
        }
        made
    });
    made.sort_unstable_by_key(|&(i, _)| i);
    made.into_iter().map(|(_, made)| made).collect()
}

/// As many threads as the machine runs at once.
pub fn all() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_made_once_and_in_order() {
        for n in [0, 1, 2, 27, 1000] {
            for threads in [0, 1, 2, 4, 40] {
                let calls = AtomicUsize::new(0);
                let made = share(n, threads, |i| {
                    calls.fetch_add(1, Ordering::Relaxed);
                    if i % 7 == 0 {
                        std::thread::yield_now();
                    }
                    i * i
                });
                assert_eq!(made, (0..n).map(|i| i * i).collect::<Vec<_>>());
                assert_eq!(calls.into_inner(), n, "{threads} threads");
            }
        }
    }

    #[test]
    #[should_panic = "the fifth"]
    fn a_panic_is_passed_on() {
        share(9, 3, |i| assert!(i != 5, "the fifth"));
    }
}
