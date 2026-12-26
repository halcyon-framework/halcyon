use super::sliding_window::SlidingWindow;
use std::ops::{Index, IndexMut};

/// A fixed-capacity series backed by a [`SlidingWindow`].
///
/// Index `0` is the newest retained element, also called the head. The tail
/// is the oldest. Ordinary iteration starts at the head, and reverse
/// iteration starts at the tail.
///
/// Reading or writing through bracket indexing panics at or beyond the
/// current length. Use [`Self::get`] or [`Self::get_mut`] for optional access.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series<T>(SlidingWindow<T>);

impl<T> Index<usize> for Series<T>
where
    T: std::fmt::Debug + Clone,
{
    type Output = T;

    fn index(&self, index: usize) -> &Self::Output {
        self.get(index).expect("Index out of bounds")
    }
}

impl<T> IndexMut<usize> for Series<T>
where
    T: std::fmt::Debug + Clone,
{
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        self.get_mut(index).expect("Index out of bounds")
    }
}

impl<T> Series<T>
where
    T: std::fmt::Debug + Clone,
{
    /// Creates an empty series with the given capacity.
    ///
    /// Zero capacity is allowed. [`Self::push`] panics at that capacity.
    pub fn new(capacity: usize) -> Self {
        Series(SlidingWindow::new(capacity))
    }

    /// Returns `true` when the series has no retained elements.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns the number of retained elements.
    #[inline]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Returns the maximum number of elements the series can retain.
    #[inline]
    pub fn capacity(&self) -> usize {
        self.0.capacity()
    }

    /// Pushes an element at the head.
    ///
    /// At capacity, replaces and returns the oldest element. With room
    /// available, returns `None`.
    ///
    /// # Panics
    ///
    /// Panics if the series has zero capacity.
    #[inline]
    pub fn push(&mut self, item: T) -> Option<T> {
        self.0.push(item)
    }

    /// Borrows the newest element, or returns `None` if the series is empty.
    #[inline]
    pub fn head(&self) -> Option<&T> {
        self.0.head()
    }

    /// Mutably borrows the newest element, or returns `None` if the series is empty.
    #[inline]
    pub fn head_mut(&mut self) -> Option<&mut T> {
        self.0.head_mut()
    }

    /// Borrows the oldest element, or returns `None` if the series is empty.
    #[inline]
    pub fn tail(&self) -> Option<&T> {
        self.0.tail()
    }

    /// Borrows an element by newest-first index, with index `0` at the head.
    /// Returns `None` if the index is at or beyond the current length.
    #[inline]
    pub fn get(&self, index: usize) -> Option<&T> {
        self.0.get_rev(index)
    }

    /// Mutably borrows an element by newest-first index, with index `0` at the head.
    /// Returns `None` if the index is at or beyond the current length.
    #[inline]
    pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        self.0.get_rev_mut(index)
    }

    /// Iterates over retained elements from newest to oldest.
    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = &T> + '_ {
        self.0.iter_rev()
    }

    /// Iterates mutably over retained elements from newest to oldest.
    #[inline]
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> + '_ {
        self.0.iter_rev_mut()
    }

    /// Iterates over retained elements from oldest to newest.
    #[inline]
    pub fn iter_rev(&self) -> impl Iterator<Item = &T> + '_ {
        self.0.iter()
    }

    /// Iterates mutably over retained elements from oldest to newest.
    #[inline]
    pub fn iter_rev_mut(&mut self) -> impl Iterator<Item = &mut T> + '_ {
        self.0.iter_mut()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_series() {
        let mut series = Series::new(5);

        series.push(1);
        series.push(2);
        series.push(3);
        series.push(4);
        series.push(5);

        assert_eq!(series.head(), Some(&5));
        assert_eq!(series.tail(), Some(&1));

        let expected = vec![&5, &4, &3, &2, &1];
        let actual: Vec<_> = series.iter().collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_index() {
        let mut series = Series::new(5);

        series.push(1);
        series.push(2);
        series.push(3);
        series.push(4);
        series.push(5);

        assert_eq!(series[0], 5);
        assert_eq!(series[1], 4);
        assert_eq!(series[4], 1);
    }

    #[test]
    fn test_index_mut() {
        let mut series = Series::new(5);

        series.push(1);
        series.push(2);
        series.push(3);
        series.push(4);
        series.push(5);

        series[0] = 10;
        series[1] = 20;
        series[4] = 50;

        assert_eq!(series[0], 10);
        assert_eq!(series[1], 20);
        assert_eq!(series[4], 50);
    }

    #[test]
    fn test_iter() {
        let mut series = Series::new(5);

        series.push(1);
        series.push(2);
        series.push(3);
        series.push(4);
        series.push(5);

        let expected = vec![&5, &4, &3, &2, &1];
        let actual: Vec<_> = series.iter().collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_iter_mut() {
        let mut series = Series::new(5);

        series.push(1);
        series.push(2);
        series.push(3);
        series.push(4);
        series.push(5);

        for item in series.iter_mut() {
            *item *= 10;
        }

        let expected = vec![&50, &40, &30, &20, &10];
        let actual: Vec<_> = series.iter().collect();
        assert_eq!(actual, expected);
    }

    #[test]
    #[should_panic]
    fn test_index_out_of_bounds() {
        let series = Series::<u64>::new(5);
        let _ = series[5];
    }

    #[test]
    #[should_panic]
    fn test_index_mut_out_of_bounds() {
        let mut series = Series::new(5);
        series[5] = 10;
    }

    #[test]
    fn test_get() {
        let mut series = Series::new(5);

        series.push(1);
        series.push(2);
        series.push(3);
        series.push(4);
        series.push(5);

        assert_eq!(series.get(0), Some(&5));
        assert_eq!(series.get(1), Some(&4));
        assert_eq!(series.get(4), Some(&1));
        assert_eq!(series.get(5), None);
    }

    #[test]
    fn test_get_range() {
        let mut series = Series::new(5);

        series.push(1);
        series.push(2);
        series.push(3);
        series.push(4);
        series.push(5);

        let expected = vec![&4, &3, &2];
        let actual: Vec<_> = (1..4).map(|i| series.get(i).unwrap()).collect();
        assert_eq!(actual, expected);

        assert_eq!(series.head(), Some(&5));
        assert_eq!(series.head_mut(), Some(&mut 5));
        assert_eq!(series.tail(), Some(&1));
    }
}
