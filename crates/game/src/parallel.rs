//! Divides work that takes longer than a frame may among the cores of the computer.

use bevy::tasks::{ComputeTaskPool, TaskPool};

/// Does the same to every thing, and returns what came of it in the same order.
pub fn map<T: Sync, R: Send + 'static>(things: &[T], act: impl Fn(&T) -> R + Send + Sync) -> Vec<R> {
    if things.len() < 2 {
        return things.iter().map(act).collect();
    }
    let pool = ComputeTaskPool::get_or_init(TaskPool::default);
    // A few portions for each core, as some take longer than others.
    let portion = things.len().div_ceil(4 * pool.thread_num().max(1));
    let act = &act;
    let done = pool.scope(|scope| {
        for things in things.chunks(portion) {
            scope.spawn(async move { things.iter().map(act).collect::<Vec<R>>() });
        }
    });
    done.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn everything_stays_in_order() {
        for count in [0, 1, 2, 7, 1000] {
            let things: Vec<usize> = (0..count).collect();
            assert_eq!(super::map(&things, |i| i * 2), (0..count).map(|i| i * 2).collect::<Vec<_>>());
        }
    }
}
