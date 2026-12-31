//! Explicit reuse of one derived presentation value.

use std::{cell::RefCell, rc::Rc};

/// One application-keyed computation shared by ordinary output sources.
///
/// The key must include every input that can change the snapshot, including
/// source identity when revisions belong to different sources. An incomplete
/// key returns stale data. Prefer a direct source when a complete, inexpensive
/// key is unavailable. This is the opt-in rule in SPEC-HAL-427 §9.
///
/// Each read extracts and compares a key. A miss computes a new snapshot.
/// A hit reuses the same allocation. Selectors and any formatting inside them
/// still run on every request. Neither a hit nor a miss certifies a checked
/// widget write, wakes a View or changes its projection and recovery policy.
///
/// Create the helper inside the View description for a fresh entry on each
/// installation. The model, key, result and callables need no Clone bound.
/// This helper is UI-local and stores no model reference from a read.
///
/// ```no_run
/// use halcyon::{core::composition::Memoized, prelude::*};
///
/// struct Batch {
///     revision: u64,
///     jobs: Vec<bool>,
/// }
///
/// struct Summary {
///     done: usize,
///     total: usize,
/// }
///
/// impl Batch {
///     fn summarize(&self) -> Summary {
///         Summary {
///             done: self.jobs.iter().filter(|done| **done).count(),
///             total: self.jobs.len(),
///         }
///     }
/// }
///
/// impl Summary {
///     fn progress(&self) -> f32 {
///         if self.total == 0 { 0.0 } else { self.done as f32 / self.total as f32 }
///     }
/// }
///
/// fn main() {
///     let batch = Batch { revision: 1, jobs: vec![true, false] };
///     let review = View::new(batch, |view| {
///         let summary = Memoized::new(|batch: &Batch| batch.revision, Batch::summarize);
///         view.label(summary.map(|s| format!("{} of {} complete", s.done, s.total)));
///         view.progress(summary.map(Summary::progress));
///     });
///
///     App::new(AppConfig::new("Batch").with_size(440.0, 240.0)).run(review);
/// }
/// ```
///
/// A tuple can distinguish a source and its revision. Explicitly retained old
/// snapshots remain usable after the one-entry cache moves to another key.
///
/// ```
/// use halcyon::core::composition::Memoized;
/// use std::rc::Rc;
///
/// struct Document {
///     identity: u64,
///     revision: u64,
///     text: String,
/// }
///
/// let lengths = Memoized::new(
///     |document: &Document| (document.identity, document.revision),
///     |document| document.text.chars().count(),
/// );
/// let mut document = Document { identity: 1, revision: 1, text: "aβ".into() };
/// let original = lengths.get(&document);
/// assert_eq!(*original, 2);
/// assert!(Rc::ptr_eq(&original, &lengths.get(&document)));
///
/// document.identity = 2;
/// document.text = "other".into();
/// let replacement = lengths.get(&document);
/// assert_eq!(*replacement, 5);
/// assert!(!Rc::ptr_eq(&original, &replacement));
/// assert_eq!(*original, 2);
/// ```
pub struct Memoized<M, V> {
    read: Rc<dyn Fn(&M) -> Rc<V>>,
}

impl<M: 'static, V: 'static> Memoized<M, V> {
    /// Start empty with an owned, exact key and a computation over the model.
    ///
    /// Neither callable runs during construction. Equal keys must imply
    /// interchangeable results for this entire instance. Only the most recent
    /// pair is retained, so A, B, A computes three times. K requires Eq and
    /// 'static and need not implement Clone. Callables are ordinary UI-local
    /// 'static functions or closures.
    ///
    /// A panicking computation leaves the previous pair intact. Application
    /// side effects, reentrant computation and dependency cycles are outside
    /// this contract.
    pub fn new<K: Eq + 'static>(key: impl Fn(&M) -> K + 'static, compute: impl Fn(&M) -> V + 'static) -> Self {
        let entry = RefCell::new(None::<(K, Rc<V>)>);

        Self {
            read: Rc::new(move |model| {
                // SPEC-HAL-427 INV-427-KEY owns the complete application key.
                // Release the entry borrow before computing or dropping values.
                let current_key = key(model);
                let hit = {
                    let cached = entry.borrow();
                    cached
                        .as_ref()
                        .and_then(|(previous, value)| (previous == &current_key).then(|| Rc::clone(value)))
                };

                if let Some(value) = hit {
                    return value;
                }

                let value = Rc::new(compute(model));
                let previous = entry.replace(Some((current_key, Rc::clone(&value))));
                drop(previous);

                value
            }),
        }
    }

    /// Read the current keyed snapshot without cloning the model or result.
    ///
    /// Every call extracts a key. Equal keys return the same Rc allocation.
    /// A miss installs a result only after computation succeeds. Retaining an
    /// Rc keeps that older snapshot alive independently of later cache reads.
    pub fn get(&self, model: &M) -> Rc<V> {
        (self.read)(model)
    }

    /// Make an owned reusable source for [`ViewBuilder::label`](super::ViewBuilder::label),
    /// [`ViewBuilder::progress`](super::ViewBuilder::progress) or an ordinary caller.
    ///
    /// With a complete key, two sources from one helper can share an expensive summary.
    /// Each read uses the same cache and runs `select`, including its formatting, even on a hit.
    /// `T` is one fixed owned `'static` result. The source outlives the borrow of
    /// this helper and can survive the original variable. Several sources share
    /// the cache without cloning the helper.
    ///
    /// SPEC-HAL-427 INV-427-MEMO-PROJECTION keeps every checked property write
    /// and refused-write recovery independent of computation reuse.
    pub fn map<T: 'static, F>(&self, select: F) -> impl Fn(&M) -> T + 'static + use<M, V, T, F>
    where
        F: Fn(&V) -> T + 'static,
    {
        let read = Rc::clone(&self.read);
        move |model| {
            let value = read(model);
            select(&value)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::Cell,
        panic::{AssertUnwindSafe, catch_unwind},
    };

    #[derive(PartialEq, Eq)]
    struct Key(u32);

    struct Model {
        key:   u32,
        value: usize,
    }

    struct Snapshot {
        value: usize,
        drops: Rc<Cell<usize>>,
    }

    impl Drop for Snapshot {
        fn drop(&mut self) {
            self.drops.set(self.drops.get() + 1);
        }
    }

    #[test]
    fn view_summary_counts_reads_selectors_and_releases_non_clone_snapshots() {
        let keys = Rc::new(Cell::new(0));
        let computes = Rc::new(Cell::new(0));
        let selects = Rc::new(Cell::new(0));
        let drops = Rc::new(Cell::new(0));
        let non_clone_capture = Key(0);
        let memo = Memoized::new(
            {
                let keys = keys.clone();
                move |model: &Model| {
                    keys.set(keys.get() + 1);
                    Key(model.key + non_clone_capture.0)
                }
            },
            {
                let computes = computes.clone();
                let drops = drops.clone();
                move |model| {
                    computes.set(computes.get() + 1);
                    Snapshot {
                        value: model.value,
                        drops: drops.clone(),
                    }
                }
            },
        );
        assert_eq!((keys.get(), computes.get()), (0, 0));
        let mut model = Model { key: 1, value: 7 };
        let old = memo.get(&model);
        assert!(Rc::ptr_eq(&old, &memo.get(&model)));
        let number = memo.map({
            let selects = selects.clone();
            move |snapshot| {
                selects.set(selects.get() + 1);
                snapshot.value
            }
        });
        let caption = memo.map(|snapshot| format!("Value {}", snapshot.value));
        assert_eq!(number(&model), 7);
        assert_eq!(caption(&model), "Value 7");
        assert_eq!((keys.get(), computes.get(), selects.get()), (4, 1, 1));

        model.key = 2;
        model.value = 8;
        let next = memo.get(&model);
        assert!(!Rc::ptr_eq(&old, &next));
        model.key = 1;
        model.value = 7;
        let again = memo.get(&model);
        assert!(!Rc::ptr_eq(&old, &again));
        assert_eq!(computes.get(), 3);
        assert_eq!(old.value, 7);
        assert_eq!(next.value, 8);
        let weak = Rc::downgrade(&again);
        drop(again);
        drop(memo);
        assert_eq!(number(&model), 7);
        assert_eq!(selects.get(), 2);
        drop(number);
        assert!(weak.upgrade().is_some(), "the second mapped source retains the entry");
        drop(caption);
        assert!(weak.upgrade().is_none());
        assert_eq!(drops.get(), 1);
        drop(old);
        drop(next);
        assert_eq!(drops.get(), 3);
    }

    #[test]
    fn view_summary_tuple_dependencies_and_instances_are_independent() {
        struct Model {
            source: u8,
            data:   u8,
            locale: u8,
        }
        let computes = Rc::new(Cell::new(0));
        let create = || {
            Memoized::new(|m: &Model| (m.source, m.data, m.locale), {
                let computes = computes.clone();
                move |m: &Model| {
                    computes.set(computes.get() + 1);
                    (m.source, m.data, m.locale)
                }
            })
        };
        let one = create();
        let other = create();
        let mut model = Model {
            source: 1,
            data:   1,
            locale: 1,
        };
        let first = one.get(&model);
        assert!(!Rc::ptr_eq(&first, &other.get(&model)));
        for expected in [(2, 1, 1), (2, 2, 1), (2, 2, 2), (1, 1, 1)] {
            (model.source, model.data, model.locale) = expected;
            assert_eq!(*one.get(&model), expected);
        }
        assert_eq!(computes.get(), 6);
        assert_eq!(*first, (1, 1, 1));
    }

    #[test]
    fn view_summary_failed_computation_preserves_the_previous_pair() {
        let memo = Memoized::new(
            |key: &u8| *key,
            |key| {
                assert_ne!(*key, 2, "application computation failed");
                usize::from(*key)
            },
        );
        let first = memo.get(&1);
        assert!(catch_unwind(AssertUnwindSafe(|| memo.get(&2))).is_err());
        assert!(Rc::ptr_eq(&first, &memo.get(&1)));
    }
}
