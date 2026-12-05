//! The documents of a project (DOC-01, DOC-02, DOC-07, DOC-08, ADR-0051): folders nested to any
//! depth, pages written in Bugaboo and uploaded files, each document with its versions; making,
//! renaming and moving inside the project, saving a page under its edit lock, uploading a file or
//! a new version of one, deleting into the trash and restoring.
//!
//! The records, their limits and the rules of the tree are `bb_core::document`; the use cases
//! depend on storage only through the port [`DocumentStore`] (`store.rs`). Every read and change
//! asks the one rule of sight in `place.rs`.

mod files;
mod page;
mod place;
mod read;
mod spot;
mod store;
mod types;
mod write;

pub use files::{finish_document_upload, start_document_upload};
pub use page::save_page;
pub use read::{document, document_versions, documents};
pub use store::DocumentStore;
pub use types::*;
pub(crate) use write::member;
pub use write::{change_document, create_document, delete_document, restore_document};
