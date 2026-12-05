//! WebAssembly bindings for the page editor, a module of its own (ADR-0011 and ADR-0009,
//! amendments 2026-12-04; PERF-04).
//!
//! This crate only passes calls through to `bb_markdown::editor`, so the browser reads and writes
//! Markdown with the very code the server renders with, and has no Markdown library of its own. It
//! holds no rule of its own. The editor loads the built module (`cargo xtask wasm`) when a page is
//! first edited, and no page before it (coding-standards §6). The document crosses as the editor's
//! JSON; the places of issue IDs are bytes of the UTF-8 text, which the package of the browser
//! turns into places in the string.

#![forbid(unsafe_code)]

use bb_markdown::editor::{self, schema::Node};
use wasm_bindgen::JsError;
use wasm_bindgen::prelude::wasm_bindgen;

/// The editor's document of a page's Markdown, or why the editor cannot hold it
/// (`bb_markdown::editor::Opened`, as JSON).
///
/// # Errors
/// The answer cannot be written as JSON, a defect.
#[wasm_bindgen]
pub fn open_page(text: &str, image_hosts: Vec<String>) -> Result<String, JsError> {
    let image_hosts = hosts(image_hosts);
    serde_json::to_string(&editor::open(text, &image_hosts))
        .map_err(|error| JsError::new(&format!("unwritable answer: {error}")))
}

/// The Markdown of the editor's document, in the one normal form of a page.
///
/// # Errors
/// The text is not a document of the editor's schema as JSON: the browser and the Rust types
/// differ, a defect that must not pass as an empty page.
#[wasm_bindgen]
pub fn page_markdown(document: &str, image_hosts: Vec<String>) -> Result<String, JsError> {
    let document: Node = serde_json::from_str(document)
        .map_err(|error| JsError::new(&format!("unreadable document: {error}")))?;
    Ok(editor::markdown(&document, &hosts(image_hosts)))
}

/// The issue IDs of a line of text: the first and the last byte of each, one after the other.
#[must_use]
#[wasm_bindgen]
pub fn issue_ids(text: &str) -> Vec<u32> {
    editor::issue_ids(text)
        .into_iter()
        .flat_map(|range| [range.start, range.end])
        .map(|place| u32::try_from(place).unwrap_or(u32::MAX))
        .collect()
}

/// Whether a link to `address` stays a link when the page is rendered.
#[must_use]
#[wasm_bindgen]
pub fn link_allowed(address: &str) -> bool {
    editor::link_allowed(address)
}

/// Whether an image from `address` is shown when the page is rendered.
#[must_use]
#[wasm_bindgen]
pub fn image_allowed(address: &str, image_hosts: Vec<String>) -> bool {
    editor::image_allowed(address, &hosts(image_hosts))
}

/// The image hosts as the editor reads them. The browser can only hand over an owned list, and
/// the editor only reads it.
fn hosts(image_hosts: Vec<String>) -> Box<[String]> {
    image_hosts.into_boxed_slice()
}
