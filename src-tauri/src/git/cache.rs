//! Keeping the last few results of costly git calls.

/// The latest results of something costly, by key, oldest first: once `cap` are kept, keeping one
/// more forgets the oldest.
pub(super) struct Recent<K, V> {
    cap: usize,
    entries: Vec<(K, V)>,
}

impl<K: PartialEq, V> Recent<K, V> {
    pub(super) const fn new(cap: usize) -> Self {
        Recent { cap, entries: Vec::new() }
    }

    pub(super) fn get(&self, key: &K) -> Option<&V> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// The entry for `key`, no longer kept: for a value that is used up, like a running `git log`.
    pub(super) fn take(&mut self, key: &K) -> Option<V> {
        let i = self.entries.iter().position(|(k, _)| k == key)?;
        Some(self.entries.remove(i).1)
    }

    /// Keep `value` as the newest, in place of an entry with the same key.
    pub(super) fn put(&mut self, key: K, value: V) {
        self.entries.retain(|(k, _)| *k != key);
        if self.entries.len() >= self.cap {
            self.entries.remove(0);
        }
        self.entries.push((key, value));
    }

    pub(super) fn retain(&mut self, mut keep: impl FnMut(&V) -> bool) {
        self.entries.retain(|(_, v)| keep(v));
    }
}

/// A cache key for `parts`: a hash of them, for keys too large to keep (a whole `show-ref` output).
pub(super) fn hash_key(parts: impl std::hash::Hash) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut h);
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_keeps_the_newest_and_replaces_by_key() {
        let mut r = Recent::new(2);
        r.put("a", 1);
        r.put("b", 2);
        r.put("a", 3); // replaces a: b is the oldest now
        r.put("c", 4);
        assert_eq!((r.get(&"a"), r.get(&"b"), r.get(&"c")), (Some(&3), None, Some(&4)));
        assert_eq!(r.take(&"a"), Some(3));
        assert_eq!(r.get(&"a"), None);
    }
}
