//! Sorting of the visible lists.

use crate::model::{Status, Task};

fn status_rank(s: Status) -> u8 {
    match s {
        Status::Progress => 1,
        _ => 0,
    }
}

/// To do first, then In progress; inside each High, Medium, Low, none; then the order added.
/// Completed tasks are not part of the active list.
pub fn sort_active(list: &[&Task]) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..list.len()).filter(|&i| list[i].status != Status::Done).collect();
    idx.sort_by_key(|&i| (status_rank(list[i].status), list[i].priority().rank(), i));
    idx
}

/// The "Completed" section: most recently completed first, ties keep list order.
pub fn sort_done(list: &[&Task]) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..list.len()).filter(|&i| list[i].status == Status::Done).collect();
    idx.sort_by(|&a, &b| list[b].done_at().cmp(&list[a].done_at()));
    idx
}
