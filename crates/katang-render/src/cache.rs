//! Bounded host-owned cache for already-loaded asset resources.
//!
//! The cache stores Arc handles and never loads or decodes resources. Its
//! limits account for descriptor payload bytes and entry count; backend,
//! decoded, staging, and GPU allocations remain the host's responsibility.
//! Eviction drops the cache's handle only. Resources remain alive while callers
//! retain cloned handles. The cache is not internally synchronized; place it
//! behind a host-selected synchronization primitive when shared across threads.

use std::collections::{HashMap, VecDeque};
use std::num::NonZeroUsize;
use std::sync::Arc;

use crate::{AssetDescriptor, AssetId};

/// Non-zero limits enforced by an AssetCache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssetCacheLimits {
    max_entries: NonZeroUsize,
    max_bytes: NonZeroUsize,
}

impl AssetCacheLimits {
    /// Creates limits, rejecting zero entry or byte budgets.
    pub const fn new(max_entries: usize, max_bytes: usize) -> Result<Self, AssetCacheError> {
        let max_entries = match NonZeroUsize::new(max_entries) {
            Some(value) => value,
            None => return Err(AssetCacheError::ZeroEntryLimit),
        };
        let max_bytes = match NonZeroUsize::new(max_bytes) {
            Some(value) => value,
            None => return Err(AssetCacheError::ZeroByteLimit),
        };
        Ok(Self {
            max_entries,
            max_bytes,
        })
    }

    /// Returns the maximum number of cached entries.
    #[must_use]
    pub const fn max_entries(self) -> usize {
        self.max_entries.get()
    }

    /// Returns the maximum declared payload bytes retained by the cache.
    #[must_use]
    pub const fn max_bytes(self) -> usize {
        self.max_bytes.get()
    }
}

/// Errors returned when configuring or inserting into an AssetCache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetCacheError {
    /// The maximum entry count must be non-zero.
    ZeroEntryLimit,
    /// The maximum byte budget must be non-zero.
    ZeroByteLimit,
    /// The asset's declared payload exceeds the entire cache byte budget.
    AssetExceedsByteLimit,
    /// The cache already contains this asset identifier.
    DuplicateAsset,
}

impl std::fmt::Display for AssetCacheError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroEntryLimit => formatter.write_str("asset cache entry limit must be non-zero"),
            Self::ZeroByteLimit => formatter.write_str("asset cache byte limit must be non-zero"),
            Self::AssetExceedsByteLimit => {
                formatter.write_str("asset payload exceeds the asset cache byte limit")
            }
            Self::DuplicateAsset => formatter.write_str("asset is already present in the cache"),
        }
    }
}

impl std::error::Error for AssetCacheError {}

#[derive(Debug)]
struct CacheEntry<T> {
    descriptor: AssetDescriptor,
    resource: Arc<T>,
}

/// A deterministic least-recently-used cache with explicit entry and byte bounds.
///
/// The cache owns one Arc per entry. get clones that handle; eviction or removal
/// releases only the cache's ownership, not handles already returned to callers.
/// Byte accounting uses AssetDescriptor::byte_len. The cache is not synchronized.
#[derive(Debug)]
pub struct AssetCache<T> {
    limits: AssetCacheLimits,
    entries: HashMap<AssetId, CacheEntry<T>>,
    least_recently_used: VecDeque<AssetId>,
    used_bytes: usize,
}

impl<T> AssetCache<T> {
    /// Creates an empty cache with enforced entry and declared-byte limits.
    #[must_use]
    pub fn new(limits: AssetCacheLimits) -> Self {
        Self {
            limits,
            entries: HashMap::new(),
            least_recently_used: VecDeque::new(),
            used_bytes: 0,
        }
    }

    /// Inserts a loaded resource, evicting least-recently-used entries as needed.
    /// Duplicate identifiers and oversized resources are rejected without mutation.
    pub fn insert(
        &mut self,
        descriptor: AssetDescriptor,
        resource: Arc<T>,
    ) -> Result<(), AssetCacheError> {
        let id = descriptor.id();
        let byte_len = descriptor.byte_len();
        if byte_len > self.limits.max_bytes() {
            return Err(AssetCacheError::AssetExceedsByteLimit);
        }
        if self.entries.contains_key(&id) {
            return Err(AssetCacheError::DuplicateAsset);
        }
        while self.entries.len() >= self.limits.max_entries()
            || self.used_bytes > self.limits.max_bytes() - byte_len
        {
            if let Some(evicted_id) = self.least_recently_used.pop_front() {
                if let Some(entry) = self.entries.remove(&evicted_id) {
                    self.used_bytes -= entry.descriptor.byte_len();
                }
            }
        }
        self.used_bytes += byte_len;
        let _ = self.entries.insert(
            id,
            CacheEntry {
                descriptor,
                resource,
            },
        );
        self.least_recently_used.push_back(id);
        Ok(())
    }

    /// Returns a cloned resource handle and marks the asset as most recently used.
    pub fn get(&mut self, id: AssetId) -> Option<Arc<T>> {
        let resource = self.entries.get(&id)?.resource.clone();
        if let Some(position) = self
            .least_recently_used
            .iter()
            .position(|entry| *entry == id)
        {
            let _ = self.least_recently_used.remove(position);
        }
        self.least_recently_used.push_back(id);
        Some(resource)
    }

    /// Removes an entry and releases the cache's resource handle.
    pub fn remove(&mut self, id: AssetId) -> Option<Arc<T>> {
        let entry = self.entries.remove(&id)?;
        if let Some(position) = self
            .least_recently_used
            .iter()
            .position(|entry| *entry == id)
        {
            self.least_recently_used.remove(position);
        }
        self.used_bytes -= entry.descriptor.byte_len();
        Some(entry.resource)
    }

    /// Returns the number of cached resources.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns whether the cache contains no resources.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the sum of declared payload bytes currently retained by the cache.
    #[must_use]
    pub const fn used_bytes(&self) -> usize {
        self.used_bytes
    }

    /// Returns the configured cache limits.
    #[must_use]
    pub const fn limits(&self) -> AssetCacheLimits {
        self.limits
    }

    /// Removes every entry and releases all cache-owned resource handles.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.least_recently_used.clear();
        self.used_bytes = 0;
    }
}

#[cfg(test)]
mod tests {
    use crate::{AssetCache, AssetCacheError, AssetCacheLimits, AssetDescriptor};
    use std::sync::{Arc, Weak};

    fn descriptor(id: u64, bytes: usize) -> AssetDescriptor {
        AssetDescriptor::new(id, bytes).expect("test metadata is valid")
    }
    fn cache(entries: usize, bytes: usize) -> AssetCache<u8> {
        AssetCache::new(AssetCacheLimits::new(entries, bytes).expect("test limits are valid"))
    }

    #[test]
    fn rejects_zero_limits() {
        assert_eq!(
            AssetCacheLimits::new(0, 1),
            Err(AssetCacheError::ZeroEntryLimit)
        );
        assert_eq!(
            AssetCacheLimits::new(1, 0),
            Err(AssetCacheError::ZeroByteLimit)
        );
    }

    #[test]
    fn enforces_entry_and_byte_bounds() {
        let mut cache = cache(2, 5);
        cache.insert(descriptor(1, 2), Arc::new(1)).expect("insert");
        cache.insert(descriptor(2, 3), Arc::new(2)).expect("insert");
        assert_eq!((cache.len(), cache.used_bytes()), (2, 5));
        cache
            .insert(descriptor(3, 2), Arc::new(3))
            .expect("bounded insert");
        assert_eq!((cache.len(), cache.used_bytes()), (2, 5));
        assert!(cache.get(descriptor(1, 2).id()).is_none());
        assert_eq!(*cache.get(descriptor(3, 2).id()).expect("new entry"), 3);
    }

    #[test]
    fn evicts_the_least_recently_used_entry() {
        let mut cache = cache(2, 8);
        cache.insert(descriptor(1, 2), Arc::new(1)).expect("insert");
        cache.insert(descriptor(2, 2), Arc::new(2)).expect("insert");
        assert!(cache.get(descriptor(1, 2).id()).is_some());
        cache.insert(descriptor(3, 2), Arc::new(3)).expect("insert");
        assert!(cache.get(descriptor(1, 2).id()).is_some());
        assert!(cache.get(descriptor(2, 2).id()).is_none());
    }

    #[test]
    fn rejects_oversized_and_duplicate_assets_without_eviction() {
        let mut cache = cache(1, 4);
        cache.insert(descriptor(1, 2), Arc::new(1)).expect("insert");
        assert_eq!(
            cache.insert(descriptor(2, 5), Arc::new(2)),
            Err(AssetCacheError::AssetExceedsByteLimit)
        );
        assert_eq!(
            cache.insert(descriptor(1, 2), Arc::new(3)),
            Err(AssetCacheError::DuplicateAsset)
        );
        assert_eq!(cache.len(), 1);
        assert!(cache.get(descriptor(1, 2).id()).is_some());
    }

    #[test]
    fn eviction_releases_cache_ownership_but_not_external_handles() {
        let mut cache = cache(1, 4);
        let resource = Arc::new(7);
        let weak: Weak<u8> = Arc::downgrade(&resource);
        cache
            .insert(descriptor(1, 2), resource.clone())
            .expect("insert");
        drop(resource);
        let external = cache.get(descriptor(1, 2).id()).expect("cached handle");
        cache.insert(descriptor(2, 2), Arc::new(8)).expect("evict");
        assert!(weak.upgrade().is_some());
        drop(external);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn remove_and_clear_update_byte_accounting() {
        let mut cache = cache(2, 8);
        cache.insert(descriptor(1, 3), Arc::new(1)).expect("insert");
        cache.insert(descriptor(2, 2), Arc::new(2)).expect("insert");
        assert!(cache.remove(descriptor(1, 3).id()).is_some());
        assert_eq!(cache.used_bytes(), 2);
        cache.clear();
        assert!(cache.is_empty());
        assert_eq!(cache.used_bytes(), 0);
    }
}
