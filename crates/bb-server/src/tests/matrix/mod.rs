//! The permission matrix (SEC-MATRIX, WP-10): every route of the API description for every kind of
//! actor, written once and generated from the description, so a route that is added without its
//! permission or its example fails on every build.
//!
//! `actors` (who asks, and what each may do, written by hand from the documents), `examples` (the
//! table of example requests, one row per route; later packages add theirs), `routes` (the run
//! over the real server on both databases) and `record` (what ran, compared with the file that the
//! check SEC-MATRIX holds against the API description). The rows of fields and of kinds of people
//! information are tests of the engine, in `bb-policy` (`tests/engine/matrix.rs`).
//!
//! These files are part of the tests of the sign-in flows (`super`), whose server and browser
//! they use.

mod actors;
mod agent_account;
mod agent_actor;
mod agent_switches;
mod ai_documents;
mod assistant;
mod declared;
mod delivery;
mod documents;
mod examples;
mod examples_agent_work;
mod examples_ai;
mod examples_dashboards;
mod examples_data_exports;
mod examples_documents;
mod examples_editing;
mod examples_fields;
mod examples_files;
mod examples_issues;
mod examples_layouts;
mod examples_people;
mod examples_people_state;
mod examples_pins;
mod examples_relations;
mod examples_releases;
mod examples_searches;
mod examples_tags;
mod examples_themes;
mod examples_time;
mod examples_timeline;
mod examples_work_times;
mod examples_workflows;
mod examples_working_hours;
mod export;
mod map;
mod record;
mod routes;
mod routes_rules;
mod tools;
