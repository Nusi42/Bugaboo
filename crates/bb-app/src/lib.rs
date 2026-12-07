//! Use cases per feature, depending only on ports (traits) for storage, files, mail and AI (ADR-0001).

#![forbid(unsafe_code)]

pub mod access;
pub mod agent_work;
pub mod agents;
pub mod ai;
pub mod auth;
pub mod backups;
pub mod boards;
pub mod calendar;
mod chips;
pub mod comments;
pub mod context;
pub mod dashboards;
pub mod documents;
pub mod editing;
pub mod event_members;
pub mod fields;
pub mod files;
pub mod first_start;
pub mod follow;
mod hashed_key;
pub mod history;
mod input;
pub mod issues;
pub mod jobs;
pub mod keeping;
pub mod layouts;
pub mod mailer;
pub mod many_changes;
pub mod member;
pub mod notifications;
pub mod offers;
mod outbox_reader;
pub mod people;
pub mod pins;
pub mod plan;
pub mod ports;
pub mod preview;
pub mod privacy;
pub mod projects;
pub mod rate_window;
pub mod recently_opened;
pub mod relations;
pub mod releases;
pub mod roles;
pub mod runs;
pub mod saved_searches;
pub mod seal;
pub mod search;
pub mod search_mail;
pub mod server_log;
pub mod settings;
mod statistics;
pub mod status;
mod store_macros;
pub mod tags;
pub mod text_index;
pub mod themes;
pub mod time;
mod walk;
pub mod work_times;
pub mod workflows;
pub mod working_hours;

#[cfg(test)]
mod tests;
