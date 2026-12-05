//! The page editor's document, both ways (ADR-0011, amendment 2026-12-04; DOC-01).
//!
//! A page is stored as Markdown and edited in the browser's editor, whose document is a tree of
//! the nodes in [`schema`]. Both directions are here, so the browser has no Markdown library of its
//! own: [`open`] reads Markdown with the parser and the pipeline of [`crate::render`] (the same
//! events, tokens and allow list the HTML is written from) into a document, and [`markdown`] writes
//! a document as Markdown in one normal form. Reading what was written gives the same document, and
//! writing it again the same text.
//!
//! A text the editor cannot hold whole is not changed to fit: [`open`] says why, and the page opens
//! as its Markdown in a plain box and is saved as it is.

pub mod schema;

mod inline;
mod read;
mod write;

use pulldown_cmark::{Event, Options as ParserOptions, Parser, Tag};
use serde::Serialize;

use std::ops::Range;

use crate::render::{self, PARSER_OPTIONS};
use crate::tokens::{self, TokenKind};
use crate::{MAX_TOKENS, Options, urls};
use schema::Node;

/// Why the editor cannot hold a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Unheld {
    /// The text has raw HTML, which the renderer shows as text.
    RawHtml,
    /// The text has a footnote.
    Footnote,
    /// The text has a heading of a level the editor does not offer (5 or 6).
    HeadingLevel,
    /// The text has another part the editor has no node for: a list where only some items have a
    /// box, a link or an image the renderer does not show, blocks nested deeper than the renderer
    /// keeps, or more text than it renders.
    Other,
}

/// What [`open`] gives: the document, or why there is none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Opened {
    /// The editor's document of the text.
    Document {
        /// The document.
        document: Box<Node>,
    },
    /// The text opens as it is, in a plain box.
    Unheld {
        /// Why.
        unheld: Unheld,
    },
}

/// What starts a footnote, which the renderer does not know and would show as a link or as text.
const FOOTNOTE_MARK: &str = "[^";

/// The editor's document of `text`, or why the editor cannot hold it. `image_hosts` are the hosts
/// of the organization's setting `content.image-hosts`, as for [`crate::render`].
#[must_use]
pub fn open(text: &str, image_hosts: &[String]) -> Opened {
    match document_of(text, image_hosts) {
        Ok(document) => {
            // The writer's text must read back as the same document, or the editor would change
            // the page on its first save.
            let written = write::markdown(&document, image_hosts);
            if document_of(&written, image_hosts).as_ref() == Ok(&document) {
                Opened::Document {
                    document: Box::new(document),
                }
            } else {
                Opened::Unheld {
                    unheld: Unheld::Other,
                }
            }
        }
        Err(unheld) => Opened::Unheld { unheld },
    }
}

/// The document as Markdown, in the one normal form of a page. A link or an image whose address the
/// renderer would not show keeps only its words.
#[must_use]
pub fn markdown(document: &Node, image_hosts: &[String]) -> String {
    write::markdown(document, image_hosts)
}

/// Whether a link to `address` stays a link when the page is rendered: the editor asks before it
/// makes one.
#[must_use]
pub fn link_allowed(address: &str) -> bool {
    urls::link_allowed(address)
}

/// Whether an image from `address` is shown when the page is rendered (our own origin, or one of
/// `image_hosts`): the editor asks before it shows one.
#[must_use]
pub fn image_allowed(address: &str, image_hosts: &[String]) -> bool {
    urls::image_allowed(address, image_hosts)
}

/// Where the issue IDs of a line of text are, as the renderer finds them (byte ranges): the editor
/// makes chips of what a person types or pastes with the one rule of an ID.
#[must_use]
pub fn issue_ids(text: &str) -> Vec<Range<usize>> {
    tokens::find(text, 0, MAX_TOKENS)
        .into_iter()
        .filter(|token| token.kind == TokenKind::IssueId)
        .map(|token| token.start..token.end)
        .collect()
}

fn document_of(text: &str, image_hosts: &[String]) -> Result<Node, Unheld> {
    if has_footnote(text) {
        return Err(Unheld::Footnote);
    }
    let read = render::read(
        text,
        &Options {
            image_hosts: image_hosts.to_vec(),
            ..Options::default()
        },
    );
    if read.raw_html {
        return Err(Unheld::RawHtml);
    }
    if read.changed || read.truncated {
        return Err(Unheld::Other);
    }
    read::document(read.items)
}

/// Whether the text has a footnote, as a parser that knows them reads it.
fn has_footnote(text: &str) -> bool {
    text.contains(FOOTNOTE_MARK)
        && Parser::new_ext(text, PARSER_OPTIONS | ParserOptions::ENABLE_FOOTNOTES).any(|event| {
            matches!(
                event,
                Event::FootnoteReference(_) | Event::Start(Tag::FootnoteDefinition(_))
            )
        })
}
