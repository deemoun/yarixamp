use rand::{Rng, SeedableRng, rngs::SmallRng, seq::SliceRandom};

/// Move within a linear queue or a shuffle history. A wrapped index starts another pass.
pub fn step(
    count: usize,
    current: Option<usize>,
    back: bool,
    repeat: bool,
    shuffled: bool,
) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let Some(index) = current.filter(|&i| i < count) else {
        return Some(0);
    };
    if back {
        index.checked_sub(1).or_else(|| {
            if shuffled {
                Some(0)
            } else {
                repeat.then_some(count - 1)
            }
        })
    } else if index + 1 < count {
        Some(index + 1)
    } else {
        repeat.then_some(0)
    }
}

pub fn shuffle(order: &mut [usize], rate: f64, seed: u64) {
    if order.len() < 2 {
        return;
    }
    let mut rng = SmallRng::seed_from_u64(seed);
    if !rate.is_finite() || rate >= 0.99 {
        order.shuffle(&mut rng);
    } else {
        let swaps = (order.len() as f64 * rate.max(0.0)).ceil() as usize;
        for _ in 0..swaps.max(1) {
            order.swap(
                rng.random_range(0..order.len()),
                rng.random_range(0..order.len()),
            );
        }
    }
}

pub enum Edit {
    Remove,
    Crop,
    Move(usize),
    Up,
    Down,
}

/// Return original row indices in their new order. Drop destinations refer to the original list.
pub fn edit(selected: &[u8], action: Edit) -> Option<Vec<usize>> {
    let count = selected.len();
    let marked = |i: &usize| selected[*i] != 0;
    let mut rows: Vec<_> = (0..count).collect();
    match action {
        Edit::Remove => rows.retain(|i| !marked(i)),
        Edit::Crop => rows.retain(marked),
        Edit::Move(destination) => {
            if destination > count {
                return None;
            }
            let insertion = (0..destination).filter(|i| !marked(i)).count();
            rows.retain(|i| !marked(i));
            rows.splice(insertion..insertion, (0..count).filter(marked));
        }
        Edit::Up => {
            if selected.first() != Some(&0) {
                return None;
            }
            for i in (1..count).filter(marked) {
                rows.swap(i, i - 1);
            }
        }
        Edit::Down => {
            if selected.last() != Some(&0) {
                return None;
            }
            for i in (0..count - 1).rev().filter(marked) {
                rows.swap(i, i + 1);
            }
        }
    }
    Some(rows)
}

/// Inserting selects the new rows, while playback follows its original row.
pub fn insertion(
    count: usize,
    current: Option<usize>,
    requested: usize,
    added: usize,
) -> Option<(usize, usize)> {
    if added == 0 {
        return None;
    }
    count.checked_add(added)?;
    let at = requested.min(count);
    let playing = match current.filter(|&i| i < count) {
        Some(i) if i >= at => i + added,
        Some(i) => i,
        None => at,
    };
    Some((at, playing))
}

pub fn sort(order: &mut [usize], mut compare: impl FnMut(usize, usize) -> std::cmp::Ordering) {
    for (i, row) in order.iter_mut().enumerate() {
        *row = i;
    }
    order.sort_by(|&a, &b| compare(a, b));
}

pub fn unique(keys: &[String]) -> Vec<usize> {
    let mut seen = std::collections::HashSet::new();
    (0..keys.len()).filter(|&i| seen.insert(&keys[i])).collect()
}

/// The host owns playlist rows. The queue owns play order and shuffle history.
#[derive(Default)]
pub struct Queue {
    order: Vec<usize>,
    cursor: Option<usize>,
    ids: Vec<[u8; 16]>,
    pub repeat: bool,
    shuffled: bool,
}

impl Queue {
    pub fn new(count: usize, shuffled: bool, repeat: bool, seed: u64) -> Self {
        let mut order: Vec<_> = (0..count).collect();
        if shuffled {
            shuffle(&mut order, 1., seed);
        }
        Self {
            order,
            cursor: (count > 0).then_some(0),
            repeat,
            shuffled,
            ids: vec![],
        }
    }

    pub fn current(&self) -> Option<usize> {
        self.order.get(self.cursor?).copied()
    }

    fn target(&self, back: bool) -> Option<usize> {
        step(
            self.order.len(),
            self.cursor,
            back,
            self.repeat,
            self.shuffled,
        )
    }

    pub fn has_previous(&self) -> bool {
        self.cursor.is_some_and(|pos| pos > 0 || self.repeat)
    }

    pub fn has_next(&self) -> bool {
        self.target(false).is_some()
    }

    pub fn peek(&self) -> Option<usize> {
        let next = self.target(false)?;
        if self.shuffled && self.cursor.is_some_and(|i| next <= i) {
            return None;
        }
        Some(self.order[next])
    }

    pub fn advance(&mut self, back: bool, morph: f64, seed: u64) -> Option<usize> {
        let next = self.target(back)?;
        if self.shuffled && !back && next == 0 && self.cursor.is_some() {
            let last = self.current();
            shuffle(&mut self.order, morph, seed);
            if self.order.len() > 1 && self.order.first().copied() == last {
                let other = SmallRng::seed_from_u64(seed).random_range(1..self.order.len());
                self.order.swap(0, other);
            }
        }
        self.cursor = Some(next);
        self.current()
    }

    pub fn order(&self) -> &[usize] {
        &self.order
    }

    pub fn restore_shuffle(&mut self, order: Vec<usize>) -> bool {
        if !self.shuffled || order.len() != self.order.len() {
            return false;
        }
        let mut seen = vec![false; order.len()];
        for &i in &order {
            if i >= seen.len() || std::mem::replace(&mut seen[i], true) {
                return false;
            }
        }
        self.cursor = self
            .current()
            .and_then(|i| order.iter().position(|&j| j == i));
        self.order = order;
        true
    }

    pub fn select(&mut self, row: usize) {
        if !self.shuffled {
            self.cursor = (row < self.order.len()).then_some(row);
            return;
        }
        if self.current() == Some(row) {
            return;
        }
        let Some(old) = self.order.iter().position(|&i| i == row) else {
            return;
        };
        self.order.remove(old);
        let pos = self
            .cursor
            .map_or(0, |i| i + usize::from(old >= i))
            .min(self.order.len());
        self.order.insert(pos, row);
        self.cursor = Some(pos);
    }

    /// Reconcile stable playlist IDs after edits. Pass usize::MAX for no selection.
    pub fn sync(
        &mut self,
        ids: &[[u8; 16]],
        current: usize,
        shuffled: bool,
        reset: bool,
        seed: u64,
    ) {
        if reset || !shuffled || !self.shuffled || self.ids.is_empty() {
            *self = Self::new(ids.len(), shuffled, self.repeat, seed);
            if shuffled {
                self.ids.extend_from_slice(ids);
                if let Some(i) = self.order.iter().position(|&row| row == current) {
                    self.order[..=i].rotate_right(1);
                }
            } else {
                self.select(current);
            }
            return;
        }
        let mut rows: std::collections::HashMap<_, _> =
            ids.iter().enumerate().map(|(i, id)| (id, i)).collect();
        let mut history = 0;
        let mut order = Vec::with_capacity(ids.len());
        let mut known = vec![false; ids.len()];
        for (i, &row) in self.order.iter().enumerate() {
            if let Some(new) = rows.remove(&self.ids[row]) {
                if Some(i) < self.cursor {
                    history += 1;
                }
                order.push(new);
                known[new] = true;
            }
        }
        let mut rng = SmallRng::seed_from_u64(seed);
        for (row, exists) in known.into_iter().enumerate() {
            if !exists {
                let lower = (history + 1).min(order.len());
                order.insert(rng.random_range(lower..=order.len()), row);
            }
        }
        self.ids = ids.to_vec();
        self.order = order;
        self.cursor = ids.len().checked_sub(1).map(|last| history.min(last));
        self.select(current);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_queue_new() -> *mut Queue {
    Box::into_raw(Box::default())
}
/// # Safety
/// Release the unique playlist handle once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_queue_free(q: *mut Queue) {
    if !q.is_null() {
        unsafe { drop(Box::from_raw(q)) }
    }
}
/// # Safety
/// In shuffle mode supply count contiguous UUIDs. The queue copies them.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn yarixamp_queue_sync(
    q: &mut Queue,
    ids: *const [u8; 16],
    count: usize,
    current: isize,
    shuffled: bool,
    reset: bool,
    seed: u64,
) {
    if !shuffled {
        if q.shuffled {
            *q = Queue::default();
        }
        q.order.truncate(count);
        q.order.extend(q.order.len()..count);
        q.select(current as usize);
    } else if count == 0 {
        *q = Queue::default();
    } else if !ids.is_null() && count <= isize::MAX as usize / 16 {
        q.sync(
            unsafe { std::slice::from_raw_parts(ids, count) },
            current as usize,
            shuffled,
            reset,
            seed,
        );
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_queue_select(q: &mut Queue, current: isize, id: Option<&[u8; 16]>) {
    if !q.shuffled || q.ids.get(current as usize) == id {
        q.select(current as usize);
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_queue_peek(q: &mut Queue, repeat: bool, available_only: bool) -> isize {
    q.repeat = repeat;
    if available_only {
        return q.has_next() as isize;
    }
    q.peek().map_or(-1, |i| i as isize)
}
#[unsafe(no_mangle)]
pub extern "C" fn yarixamp_queue_advance(
    q: &mut Queue,
    back: bool,
    repeat: bool,
    morph: f64,
    seed: u64,
) -> isize {
    q.repeat = repeat;
    q.advance(back, morph, seed).map_or(-1, |i| i as isize)
}

#[test]
fn history_survives_edits_and_repeat() {
    let ids = [[1; 16], [2; 16], [3; 16]];
    let mut q = Queue::default();
    q.sync(&ids, 1, true, true, 9);
    let next = q.peek().unwrap();
    assert_eq!(q.advance(false, 1., 1), Some(next));
    q.sync(&[ids[next], ids[1], [4; 16]], 0, true, false, 7);
    assert_eq!(q.advance(true, 1., 1), Some(1));
    assert_eq!(q.advance(false, 1., 1), Some(0));
    assert_eq!(q.advance(false, 1., 1), Some(2));
    assert!(!q.has_next());
    q.repeat = true;
    assert!(q.has_next() && q.peek().is_none());
    assert_ne!(q.advance(false, 1., 3), Some(2));
}
