//! *Recently opened* (CFG-03, ADR-0050, decision 6): the last issues and documents a person opened,
//! at most [`RECENTLY_OPENED_MOST`](bb_core::recently_opened::RECENTLY_OPENED_MOST), kept for the
//! person on the server so they follow them from one device to the next.
//!
//! - **The person's own.** Only a session reaches the routes, never an access key, and the list is
//!   in nobody else's answer; it goes at *Remove a person*.
//! - **Recorded by the screen, not by a read.** A read of an issue or a document writes nothing, so
//!   an access key or an AI app that reads leaves no trace; the screen says what the person opened.
//! - **Each target's own rule of sight.** An issue is listed for the person who sees it, a page or a
//!   file by the one rule of sight of documents; what they no longer see, or is gone or in the
//!   trash, is left out without a word and without a gap, and an open of such a thing is refused as
//!   one that is not there, so nothing is recorded or told.

mod read;
mod store;
mod types;
mod write;

pub use read::recently_opened;
pub use store::OpenedStore;
pub use types::*;
pub use write::open_item;
