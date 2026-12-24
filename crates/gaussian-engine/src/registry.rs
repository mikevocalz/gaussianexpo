use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

/// Objects that native code refers to by number.
///
/// Numbers are never reused, so a stale one is an error instead of a dangling pointer.
pub(crate) struct Registry<T> {
    entries: Mutex<Option<Entries<T>>>,
}

struct Entries<T> {
    next: u32,
    objects: HashMap<u32, Arc<T>>,
}

impl<T> Registry<T> {
    pub const fn new() -> Self {
        Self { entries: Mutex::new(None) }
    }

    fn lock(&self) -> MutexGuard<'_, Option<Entries<T>>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn insert(&self, object: T) -> u32 {
        let mut guard = self.lock();
        let entries = guard.get_or_insert_with(|| Entries { next: 1, objects: HashMap::new() });
        let id = entries.next;
        entries.next = id.checked_add(1).expect("fewer than 2^32 objects are created");
        entries.objects.insert(id, Arc::new(object));
        id
    }

    pub fn get(&self, id: u32) -> Option<Arc<T>> {
        self.lock().as_ref()?.objects.get(&id).cloned()
    }

    pub fn remove(&self, id: u32) {
        let removed = self.lock().as_mut().and_then(|entries| entries.objects.remove(&id));
        // Dropped here, after the lock, because freeing a large object takes a while.
        drop(removed);
    }
}
