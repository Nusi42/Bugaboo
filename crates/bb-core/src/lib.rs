//! Domain types, IDs, error codes, domain events and field types. Does no I/O (architecture §4).

#![forbid(unsafe_code)]

// The derive macros write `::bb_core::…`, which inside this crate means the crate itself.
extern crate self as bb_core;

#[macro_use]
pub mod words;

pub mod access;
pub mod access_key;
pub mod access_list;
pub mod agent;
pub mod agent_records;
pub mod agent_request;
pub mod agent_work;
pub mod ai;
pub mod app_paths;
pub mod backup;
pub mod comment;
pub mod contrast;
pub mod dashboard;
pub mod data_export;
pub mod data_folder;
pub mod document;
pub mod document_restriction;
pub mod document_search;
pub mod e_mail_change;
pub mod edit;
pub mod entities;
pub mod error_code;
pub mod event;
pub mod fields;
pub mod file_check;
pub mod files;
pub mod follow;
pub mod given;
pub mod handle;
pub mod hex;
pub mod history;
pub mod holidays;
pub mod id;
pub mod issue;
pub mod job;
pub mod keeping;
pub mod layout;
pub mod lookup;
pub mod mail;
pub mod many_changes;
pub mod mark;
pub mod message;
pub mod migration;
pub mod names;
pub mod network;
pub mod notification;
pub mod oauth;
pub mod offer;
pub mod outbox;
pub mod own_choices;
pub mod own_fields;
pub mod own_fields_value;
pub mod paging;
pub mod people_kinds;
pub mod person;
pub mod personal;
pub mod pin;
pub mod plain;
pub mod plan;
pub mod project;
pub mod project_release;
pub mod readable_id;
pub mod recently_opened;
pub mod relation;
pub mod release;
pub mod removal;
pub mod run;
pub mod saved_search;
pub mod search_mail;
pub mod secret;
pub mod security_log;
pub mod service;
pub mod settings;
pub mod sign_in;
pub mod sign_up_invitation;
pub mod system_answer;
pub mod tags;
pub mod technical;
pub mod text;
pub mod text_index;
pub mod text_words;
pub mod theme;
pub mod time;
pub mod totals;
pub mod version;
pub mod walk_index;
pub mod whose;
#[macro_use]
pub mod wording;
pub mod work_times;
pub mod workflow;
pub mod working_time;

pub use error_code::{ErrorCode, Problem};
pub use event::DomainEvent;
pub use words::UnknownWord;

// Used by the integration test in tests/compile_fail.rs only (`unused_crate_dependencies`).
#[cfg(test)]
use trybuild as _;
