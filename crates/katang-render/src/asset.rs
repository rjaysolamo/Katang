//! Validated, renderer-independent metadata for host-loaded assets.
//!
//! This module does not read files, decode payloads, or own backend handles.
//! Hosts load resources and retain ownership; renderers may use descriptors to
//! identify resources and account for their declared payload size.

use std::num::{NonZeroU64, NonZeroUsize};

/// Stable, non-zero identifier assigned to an asset by its host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AssetId(NonZeroU64);

impl AssetId {
    /// Creates an asset identifier, rejecting the reserved zero value.
    pub const fn new(value: u64) -> Result<Self, AssetMetadataError> {
        match NonZeroU64::new(value) {
            Some(value) => Ok(Self(value)),
            None => Err(AssetMetadataError::ZeroId),
        }
    }

    /// Returns the underlying identifier value.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0.get()
    }
}

/// Validated metadata supplied by a host asset loader.
///
/// The declared payload size is not a promise about decoded or GPU allocation
/// size. Backends must account for their own upload and staging allocations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssetDescriptor {
    id: AssetId,
    byte_len: NonZeroUsize,
}

impl AssetDescriptor {
    /// Creates a descriptor, rejecting zero identifiers and empty payloads.
    pub const fn new(id: u64, byte_len: usize) -> Result<Self, AssetMetadataError> {
        let id = match AssetId::new(id) {
            Ok(id) => id,
            Err(error) => return Err(error),
        };
        let byte_len = match NonZeroUsize::new(byte_len) {
            Some(byte_len) => byte_len,
            None => return Err(AssetMetadataError::EmptyPayload),
        };
        Ok(Self { id, byte_len })
    }

    /// Returns the stable host-assigned asset identifier.
    #[must_use]
    pub const fn id(self) -> AssetId {
        self.id
    }

    /// Returns the declared loaded-payload size in bytes.
    #[must_use]
    pub const fn byte_len(self) -> usize {
        self.byte_len.get()
    }
}

/// Validation failures for host-supplied asset metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetMetadataError {
    /// Asset identifier zero is reserved as invalid.
    ZeroId,
    /// A loaded asset must declare a non-zero payload size.
    EmptyPayload,
}

impl std::fmt::Display for AssetMetadataError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroId => formatter.write_str("asset identifier must be non-zero"),
            Self::EmptyPayload => formatter.write_str("asset payload size must be non-zero"),
        }
    }
}

impl std::error::Error for AssetMetadataError {}

/// Host-managed lifecycle state for loading an asset.
///
/// This enum models state only; it does not start tasks, perform I/O, retry
/// failures, or impose an asynchronous runtime. The host owns transitions and
/// decides when a failed load should be retried. A ready value is owned by the
/// state and may be an `Arc` when shared ownership is required.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetLoadState<T, E> {
    /// No load has been started.
    NotLoaded,
    /// A host loader is currently obtaining or preparing the resource.
    Loading,
    /// The resource has been loaded and validated by the host.
    Ready(T),
    /// The host loader failed; the typed error is preserved for the caller.
    Failed(E),
}

impl<T, E> AssetLoadState<T, E> {
    /// Returns true while the host reports an active load.
    #[must_use]
    pub const fn is_loading(&self) -> bool {
        matches!(self, Self::Loading)
    }

    /// Borrows the ready resource, if loading succeeded.
    #[must_use]
    pub const fn as_ready(&self) -> Option<&T> {
        match self {
            Self::Ready(resource) => Some(resource),
            Self::NotLoaded | Self::Loading | Self::Failed(_) => None,
        }
    }

    /// Borrows the load error, if loading failed.
    #[must_use]
    pub const fn as_error(&self) -> Option<&E> {
        match self {
            Self::Failed(error) => Some(error),
            Self::NotLoaded | Self::Loading | Self::Ready(_) => None,
        }
    }

    /// Converts the state by mapping only a successfully loaded resource.
    pub fn map<U>(self, map: impl FnOnce(T) -> U) -> AssetLoadState<U, E> {
        match self {
            Self::NotLoaded => AssetLoadState::NotLoaded,
            Self::Loading => AssetLoadState::Loading,
            Self::Ready(resource) => AssetLoadState::Ready(map(resource)),
            Self::Failed(error) => AssetLoadState::Failed(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AssetDescriptor, AssetId, AssetLoadState, AssetMetadataError};

    #[test]
    fn rejects_zero_asset_identifier() {
        assert_eq!(AssetId::new(0), Err(AssetMetadataError::ZeroId));
        assert_eq!(AssetDescriptor::new(0, 1), Err(AssetMetadataError::ZeroId));
    }

    #[test]
    fn rejects_empty_payload() {
        assert_eq!(
            AssetDescriptor::new(1, 0),
            Err(AssetMetadataError::EmptyPayload)
        );
    }

    #[test]
    fn preserves_validated_metadata() {
        let descriptor = AssetDescriptor::new(42, 4096).expect("valid metadata");
        assert_eq!(descriptor.id().get(), 42);
        assert_eq!(descriptor.byte_len(), 4096);
    }

    #[test]
    fn asset_load_state_preserves_lifecycle_and_typed_failure() {
        let not_loaded: AssetLoadState<u32, &'static str> = AssetLoadState::NotLoaded;
        let loading: AssetLoadState<u32, &'static str> = AssetLoadState::Loading;
        let ready = AssetLoadState::<u32, &'static str>::Ready(42);
        let failed = AssetLoadState::<u32, &'static str>::Failed("decode failed");

        assert!(matches!(not_loaded, AssetLoadState::NotLoaded));
        assert!(loading.is_loading());
        assert_eq!(ready.as_ready(), Some(&42));
        assert_eq!(failed.as_error(), Some(&"decode failed"));
        assert_eq!(
            failed.map(|value| value.to_string()),
            AssetLoadState::Failed("decode failed")
        );
    }

    #[test]
    fn asset_load_state_map_preserves_non_ready_states() {
        let not_loaded: AssetLoadState<u32, &'static str> = AssetLoadState::NotLoaded;
        let loading: AssetLoadState<u32, &'static str> = AssetLoadState::Loading;
        let failed: AssetLoadState<u32, &'static str> = AssetLoadState::Failed("offline");

        assert_eq!(
            not_loaded.map(|value| value.to_string()),
            AssetLoadState::NotLoaded
        );
        assert_eq!(
            loading.map(|value| value.to_string()),
            AssetLoadState::Loading
        );
        assert_eq!(
            failed.map(|value| value.to_string()),
            AssetLoadState::Failed("offline")
        );
    }
}
