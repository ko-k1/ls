//! How many threads to use, and when threads are worth using at all.
//!
//! Listing is mostly system calls and short sorts, which stop getting faster
//! after a few threads. On an 8-core aarch64 machine under PRoot, using every
//! core was slower than the limits below by 1.4x for `-1` on 10k names and
//! 1.6x for `-R` on a tree of small directories. The limits have not been
//! measured on a native kernel, where threads and system calls are cheaper.

use std::env;
use std::sync::OnceLock;
use std::thread;

use rayon::ThreadPoolBuilder;

/// Most threads in rayon's pool, which loads, sorts and renders the entries
/// of one large directory. Two are as fast at 10k names; four win at 50k.
const MAX_POOL_THREADS: usize = 4;

/// Most threads listing directories ahead of the main thread, which lists
/// directories too.
const MAX_WALK_WORKERS: usize = 2;

fn available(limit: usize) -> usize {
    thread::available_parallelism().map_or(1, |count| count.get().min(limit))
}

/// How many worker threads a traversal may start.
pub fn walk_workers() -> usize {
    available(MAX_WALK_WORKERS)
}

/// Whether to process `len` items on rayon's pool: there are at least
/// `threshold` of them, and more than one thread to share them.
///
/// Every use of rayon must be guarded by this function, because the first
/// call that returns `true` sizes the pool. The pool starts only then, so
/// small listings never pay for it.
pub fn worthwhile(len: usize, threshold: usize) -> bool {
    static POOL: OnceLock<bool> = OnceLock::new();
    len >= threshold && *POOL.get_or_init(start_pool)
}

/// Start the pool, returning `false` if work should stay on one thread.
fn start_pool() -> bool {
    // An explicit thread count overrides the limit; rayon reads it itself.
    if env::var_os("RAYON_NUM_THREADS").is_some() {
        return true;
    }
    let threads = available(MAX_POOL_THREADS);
    threads > 1
        && ThreadPoolBuilder::new()
            .num_threads(threads)
            .build_global()
            .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_counts_are_limited() {
        assert!((1..=MAX_WALK_WORKERS).contains(&walk_workers()));
        if worthwhile(1, 1) && env::var_os("RAYON_NUM_THREADS").is_none() {
            assert!((2..=MAX_POOL_THREADS).contains(&rayon::current_num_threads()));
        }
    }

    #[test]
    fn few_items_stay_on_one_thread() {
        assert!(!worthwhile(0, 1));
        assert!(!worthwhile(255, 256));
    }
}
