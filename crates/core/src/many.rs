//! Working on many pictures at the same time, but not on more than the memory holds.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// The memory that all pictures together may take, in bytes.
const MEMORY: u64 = 3 << 30;
/// So many times the size of its file a picture takes while it is worked on.
const TIMES: u64 = 8;

/// How many pictures like this file are read at the same time.
pub fn at_once(like: Option<&PathBuf>) -> usize {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let size = like.and_then(|p| p.metadata().ok()).map_or(0, |m| m.len());
    ((MEMORY / (TIMES * size).max(1)).min(cores as u64) as usize).max(2)
}

/// Does something for all of them, `n` at a time, and gives the results in their order. These threads are apart from the ones that share the work on one
/// picture: a thread that waits for a part of its own picture would begin with another one meanwhile, and all would be in memory at once.
pub fn each<T: Sync, R: Send>(all: &[T], n: usize, f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let (next, made) = (AtomicUsize::new(0), Mutex::new(Vec::with_capacity(all.len())));
    let work = || {
        while let Some((i, x)) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|i| Some((i, all.get(i)?))) {
            let r = f(x);
            made.lock().unwrap_or_else(|e| e.into_inner()).push((i, r));
        }
    };
    std::thread::scope(|s| (0..n.clamp(1, all.len().max(1))).for_each(|_| drop(s.spawn(work))));
    let mut made = made.into_inner().unwrap_or_else(|e| e.into_inner());
    made.sort_by_key(|m| m.0);
    made.into_iter().map(|m| m.1).collect()
}

/// The same, where each one can be changed.
pub fn change<T: Send>(all: &mut [T], n: usize, f: impl Fn(&mut T) + Sync) {
    let all: Vec<Mutex<&mut T>> = all.iter_mut().map(Mutex::new).collect();
    each(&all, n, |x| f(&mut x.lock().unwrap_or_else(|e| e.into_inner())));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_results_have_the_order_of_the_things() {
        let all: Vec<usize> = (0..200).collect();
        assert_eq!(each(&all, 7, |i| i * 3), all.iter().map(|i| i * 3).collect::<Vec<_>>());
        let mut more = all.clone();
        change(&mut more, 5, |i| *i += 1);
        assert_eq!(more, (1..201).collect::<Vec<_>>());
        assert!(each(&[] as &[u8], 4, |b| *b).is_empty() && at_once(None) >= 2);
    }
}
