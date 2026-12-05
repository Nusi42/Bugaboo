//! The one list of what the page editor can hold (ADR-0011, amendment 2026-12-04): its nodes, their
//! content and attributes, and its marks. It is what this crate renders and nothing more. The
//! reader and the writer of this module know exactly these, and `cargo xtask gen editor-schema`
//! writes the same list into the editor's schema in the browser (`editor-schema.generated.ts`,
//! DOC-GENERATED), so the editor cannot hold what Markdown cannot say.
//!
//! The document is the editor's own JSON (`ProseMirror`'s): a node has a `type`, its `attrs`, its
//! `content`, and a text node its `text` and `marks`. Attributes the editor adds that are not
//! listed here are ignored when a document is read.

use serde::{Deserialize, Serialize};

/// The levels of heading the editor offers. A text with a heading of another level opens as text.
pub const HEADING_LEVELS: [u8; 4] = [1, 2, 3, 4];

/// A node of the editor's document. Its name in the editor's schema is the one serde writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeKind {
    /// The whole page.
    Doc,
    /// A paragraph.
    Paragraph,
    /// A piece of text with its marks.
    Text,
    /// A heading of a level in [`HEADING_LEVELS`].
    Heading,
    /// A quote.
    Blockquote,
    /// A block of code, with the language its fence names.
    CodeBlock,
    /// A list.
    BulletList,
    /// A numbered list, with the number of its first item.
    OrderedList,
    /// An item of a list or a numbered list.
    ListItem,
    /// A checklist.
    TaskList,
    /// An item of a checklist, done or not.
    TaskItem,
    /// A table; its first row is its head.
    Table,
    /// A row of a table.
    TableRow,
    /// A cell of the head of a table.
    TableHeader,
    /// A cell of a table.
    TableCell,
    /// A horizontal line.
    HorizontalRule,
    /// A line break inside a paragraph.
    HardBreak,
    /// An image, from the organization's image hosts or the project's own files.
    Image,
    /// An issue ID, shown as a chip when the reader may see the issue.
    IssueChip,
}

/// A mark on inline content. Its name in the editor's schema is the one serde writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MarkKind {
    /// A link (the allow list of `urls`).
    Link,
    /// Bold.
    Bold,
    /// Italic.
    Italic,
    /// Struck through.
    Strike,
    /// Code in a line.
    Code,
}

/// What the editor's schema says about one node: what it may hold (`ProseMirror`'s content
/// expression), its group, whether it stands in a line of text, whether it is one piece the cursor
/// does not enter, which marks it allows inside (`None`: all) and the attributes it keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeSpec {
    /// The node.
    pub kind: NodeKind,
    /// What it may hold, as `ProseMirror`'s content expression; empty for a leaf.
    pub content: &'static str,
    /// Its group (`block`, `inline`), empty for a node that only stands in another.
    pub group: &'static str,
    /// It stands in a line of text.
    pub inline: bool,
    /// It is one piece that the cursor does not enter.
    pub atom: bool,
    /// The marks it allows inside, as `ProseMirror` writes them; `None` for all.
    pub marks: Option<&'static str>,
    /// The attributes it keeps (the fields of [`Attrs`] it uses).
    pub attrs: &'static [&'static str],
}

const BLOCK: &str = "block";
const INLINE: &str = "inline";
/// The attribute of a list that says whether it is written without blank lines between its items.
const TIGHT: &str = "tight";

const fn block(kind: NodeKind, content: &'static str, attrs: &'static [&'static str]) -> NodeSpec {
    NodeSpec {
        kind,
        content,
        group: BLOCK,
        inline: false,
        atom: false,
        marks: None,
        attrs,
    }
}

const fn part(kind: NodeKind, content: &'static str, attrs: &'static [&'static str]) -> NodeSpec {
    NodeSpec {
        kind,
        content,
        group: "",
        inline: false,
        atom: false,
        marks: None,
        attrs,
    }
}

const fn inline(kind: NodeKind, atom: bool, attrs: &'static [&'static str]) -> NodeSpec {
    NodeSpec {
        kind,
        content: "",
        group: INLINE,
        inline: true,
        atom,
        marks: None,
        attrs,
    }
}

/// Every node, once. The content of a list item starts with a paragraph, as the editor's lists
/// need; a cell of a table holds one paragraph, because a cell of a Markdown table is one line.
pub const NODES: [NodeSpec; 19] = [
    part(NodeKind::Doc, "block+", &[]),
    block(NodeKind::Paragraph, "inline*", &[]),
    inline(NodeKind::Text, false, &[]),
    block(NodeKind::Heading, "inline*", &["level"]),
    block(NodeKind::Blockquote, "block+", &[]),
    NodeSpec {
        marks: Some(""),
        ..block(NodeKind::CodeBlock, "text*", &["language"])
    },
    block(NodeKind::BulletList, "listItem+", &[TIGHT]),
    block(NodeKind::OrderedList, "listItem+", &["start", TIGHT]),
    part(NodeKind::ListItem, "paragraph block*", &[]),
    block(NodeKind::TaskList, "taskItem+", &[TIGHT]),
    part(NodeKind::TaskItem, "paragraph block*", &["checked"]),
    block(NodeKind::Table, "tableRow+", &[]),
    part(NodeKind::TableRow, "(tableHeader | tableCell)+", &[]),
    part(NodeKind::TableHeader, "paragraph", &[]),
    part(NodeKind::TableCell, "paragraph", &[]),
    block(NodeKind::HorizontalRule, "", &[]),
    inline(NodeKind::HardBreak, false, &[]),
    inline(NodeKind::Image, true, &["src", "alt", "title"]),
    inline(NodeKind::IssueChip, true, &["id"]),
];

/// Every mark, in the order they are written around a text: a link outside, code inside.
pub const MARKS: [MarkKind; 5] = [
    MarkKind::Link,
    MarkKind::Bold,
    MarkKind::Italic,
    MarkKind::Strike,
    MarkKind::Code,
];

/// The attributes of a mark (only a link has any).
pub const LINK_ATTRS: [&str; 2] = ["href", "title"];

/// The attributes of a node or a mark that the editor and Markdown share. The editor may send more;
/// those are not read.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attrs {
    /// The level of a heading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
    /// The number of the first item of a numbered list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<u64>,
    /// A list whose items stand without an empty line between them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tight: Option<bool>,
    /// An item of a checklist is done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<bool>,
    /// The language a fence of code names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// The address of an image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub src: Option<String>,
    /// The description of an image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt: Option<String>,
    /// The title of a link or an image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The address of a link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
    /// The issue ID of a chip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

impl Attrs {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// A mark on a text or an inline node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    /// What mark it is.
    #[serde(rename = "type")]
    pub kind: MarkKind,
    /// Its attributes (a link's address and title).
    #[serde(default, skip_serializing_if = "Attrs::is_empty")]
    pub attrs: Attrs,
}

/// A node of the editor's document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    /// What node it is.
    #[serde(rename = "type")]
    pub kind: NodeKind,
    /// Its attributes.
    #[serde(default, skip_serializing_if = "Attrs::is_empty")]
    pub attrs: Attrs,
    /// The nodes it holds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub content: Vec<Node>,
    /// The marks of a text or an inline node.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
    /// The text of a text node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

impl Node {
    /// A node without attributes, holding `content`.
    #[must_use]
    pub fn new(kind: NodeKind, content: Vec<Self>) -> Self {
        Self {
            kind,
            attrs: Attrs::default(),
            content,
            marks: Vec::new(),
            text: None,
        }
    }

    /// The node with these attributes.
    #[must_use]
    pub fn with(mut self, attrs: Attrs) -> Self {
        self.attrs = attrs;
        self
    }

    /// A text with its marks.
    #[must_use]
    pub fn text(text: impl Into<String>, marks: Vec<Mark>) -> Self {
        Self {
            text: Some(text.into()),
            marks,
            ..Self::new(NodeKind::Text, Vec::new())
        }
    }

    /// The text of a text node, empty for any other.
    #[must_use]
    pub fn text_str(&self) -> &str {
        self.text.as_deref().unwrap_or_default()
    }
}

impl Mark {
    /// A mark without attributes.
    #[must_use]
    pub fn new(kind: MarkKind) -> Self {
        Self {
            kind,
            attrs: Attrs::default(),
        }
    }
}
