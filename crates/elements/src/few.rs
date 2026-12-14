//! A list that usually holds one entry: none and one are held in
//! place, and only more are a `Vec`. A kept box's part lists the
//! cursors and the visible elements it painted, nearly always one of
//! each, and a `Vec` for one entry was an allocation for every box.

/// No entry, one, or more, in the order given.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) enum Few<T> {
    #[default]
    None,
    One(T),
    More(Vec<T>),
}

impl<T> Few<T> {
    /// The entries, in order.
    pub(crate) fn as_slice(&self) -> &[T] {
        match self {
            Self::None => &[],
            Self::One(entry) => std::slice::from_ref(entry),
            Self::More(entries) => entries,
        }
    }
}

impl<T> FromIterator<T> for Few<T> {
    fn from_iter<I: IntoIterator<Item = T>>(entries: I) -> Self {
        let mut entries = entries.into_iter();
        let Some(first) = entries.next() else {
            return Self::None;
        };
        let Some(second) = entries.next() else {
            return Self::One(first);
        };
        let mut more = vec![first, second];
        more.extend(entries);
        Self::More(more)
    }
}

#[cfg(test)]
#[path = "few_tests.rs"]
mod tests;
