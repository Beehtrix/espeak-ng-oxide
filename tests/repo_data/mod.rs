//! Shared loading for tests that need the repository's `espeak-ng-data`.

include!("load_from.rs");

/// Loads from the repository's data, or returns `None` when the checkout has none.
///
/// # Panics
/// Panics when [`load_from`] does.
pub fn load<T, E: Display>(build: impl FnOnce(&Path) -> Result<T, E>) -> Option<T> {
    load_from(
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/espeak-ng-data")),
        build,
    )
}
