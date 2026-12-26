/// The clock of the scheduler, and what `FireThreadState::Sleeping` holds:
/// `std::time::Instant`, except in the browser, where that one panics and this
/// is the `Instant` of the `web-time` crate.
#[cfg(not(all(target_family = "wasm", target_os = "unknown")))]
pub use std::time::Instant as FireInstant;

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub use web_time::Instant as FireInstant;
