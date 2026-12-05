//! Markdown to the editor's document: the items of the render pipeline (`render::read`), the same
//! events and the same tokens the HTML is written from, made into nodes instead of tags.

use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Tag, TagEnd};

use super::Unheld;
use super::schema::{Attrs, HEADING_LEVELS, Mark, MarkKind, Node, NodeKind};
use crate::html::Item;
use crate::tokens::TokenKind;

/// The document of `items`, or why the editor cannot hold it.
pub(super) fn document(items: Vec<Item>) -> Result<Node, Unheld> {
    let mut builder = Builder::default();
    for item in items {
        match item {
            Item::Event(event) => builder.event(event)?,
            Item::Token {
                kind: TokenKind::IssueId,
                text,
                ..
            } => builder.inline(Node::new(NodeKind::IssueChip, Vec::new()).with(Attrs {
                id: Some(text),
                ..Attrs::default()
            })),
            // A name stays text in the editor; it is a name again when the page is rendered.
            Item::Token { text, .. } => builder.text(&text),
        }
    }
    builder.finish()
}

/// A node being built, and whether the reader opened it because inline content came where a block
/// must be (the items of a tight list and the cells of a table hold no paragraph in Markdown).
struct Open {
    node: Node,
    implicit: bool,
}

/// An image while its description is collected.
struct OpenImage {
    attrs: Attrs,
    alt: String,
    marks: Vec<Mark>,
}

#[derive(Default)]
struct Builder {
    stack: Vec<Open>,
    marks: Vec<Mark>,
    image: Option<OpenImage>,
    in_table_head: bool,
    /// For each open list: has one of its items a paragraph of its own (a loose list)?
    loose: Vec<bool>,
    done: Vec<Node>,
    /// A part was read that the editor cannot hold.
    unheld: Option<Unheld>,
}

impl Builder {
    fn event(&mut self, event: Event<'static>) -> Result<(), Unheld> {
        match event {
            Event::Start(tag) => self.start(tag)?,
            Event::End(tag) => self.end(tag),
            Event::Text(text) => self.text(&text),
            Event::Code(code) => {
                if let Some(image) = &mut self.image {
                    image.alt.push_str(&code);
                } else {
                    let mut marks = self.marks.clone();
                    marks.push(Mark::new(MarkKind::Code));
                    self.inline(Node::text(code.into_string(), marks));
                }
            }
            Event::SoftBreak => self.text("\n"),
            Event::HardBreak => {
                if self.image.is_none() {
                    self.inline(Node::new(NodeKind::HardBreak, Vec::new()));
                }
            }
            Event::Rule => self.block(Node::new(NodeKind::HorizontalRule, Vec::new())),
            Event::TaskListMarker(done) => self.check(done),
            // Raw HTML made the pipeline say `changed` before; math and footnotes are not enabled.
            _ => return Err(Unheld::Other),
        }
        Ok(())
    }

    fn start(&mut self, tag: Tag<'static>) -> Result<(), Unheld> {
        match tag {
            Tag::Paragraph => {
                if self.top_is(&[NodeKind::ListItem])
                    && let Some(loose) = self.loose.last_mut()
                {
                    *loose = true;
                }
                self.open(Node::new(NodeKind::Paragraph, Vec::new()));
            }
            Tag::Heading { level, .. } => {
                let level = heading_number(level);
                if !HEADING_LEVELS.contains(&level) {
                    return Err(Unheld::HeadingLevel);
                }
                self.open(Node::new(NodeKind::Heading, Vec::new()).with(Attrs {
                    level: Some(level),
                    ..Attrs::default()
                }));
            }
            Tag::BlockQuote(None) => self.open(Node::new(NodeKind::Blockquote, Vec::new())),
            Tag::CodeBlock(kind) => {
                let language = match kind {
                    CodeBlockKind::Fenced(info) if !info.is_empty() => Some(info.into_string()),
                    _ => None,
                };
                self.open(Node::new(NodeKind::CodeBlock, Vec::new()).with(Attrs {
                    language,
                    ..Attrs::default()
                }));
            }
            Tag::List(first) => {
                self.loose.push(false);
                let list = match first {
                    None => Node::new(NodeKind::BulletList, Vec::new()),
                    Some(start) => Node::new(NodeKind::OrderedList, Vec::new()).with(Attrs {
                        start: Some(start),
                        ..Attrs::default()
                    }),
                };
                self.open(list);
            }
            Tag::Item => self.open(Node::new(NodeKind::ListItem, Vec::new())),
            Tag::Table(_) => self.open(Node::new(NodeKind::Table, Vec::new())),
            Tag::TableHead => {
                self.in_table_head = true;
                self.open(Node::new(NodeKind::TableRow, Vec::new()));
            }
            Tag::TableRow => self.open(Node::new(NodeKind::TableRow, Vec::new())),
            Tag::TableCell => {
                let kind = if self.in_table_head {
                    NodeKind::TableHeader
                } else {
                    NodeKind::TableCell
                };
                self.open(Node::new(kind, Vec::new()));
            }
            Tag::Emphasis => self.marks.push(Mark::new(MarkKind::Italic)),
            Tag::Strong => self.marks.push(Mark::new(MarkKind::Bold)),
            Tag::Strikethrough => self.marks.push(Mark::new(MarkKind::Strike)),
            Tag::Link {
                dest_url, title, ..
            } => self.marks.push(Mark {
                kind: MarkKind::Link,
                attrs: Attrs {
                    href: Some(dest_url.into_string()),
                    title: non_empty(title.into_string()),
                    ..Attrs::default()
                },
            }),
            Tag::Image {
                dest_url, title, ..
            } => {
                self.image = Some(OpenImage {
                    attrs: Attrs {
                        src: Some(dest_url.into_string()),
                        title: non_empty(title.into_string()),
                        ..Attrs::default()
                    },
                    alt: String::new(),
                    marks: self.marks.clone(),
                });
            }
            _ => return Err(Unheld::Other),
        }
        Ok(())
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Link => {
                self.marks.pop();
            }
            TagEnd::Image => {
                if let Some(image) = self.image.take() {
                    let mut node = Node::new(NodeKind::Image, Vec::new()).with(Attrs {
                        alt: non_empty(image.alt),
                        ..image.attrs
                    });
                    node.marks = sorted(image.marks);
                    self.inline(node);
                }
            }
            TagEnd::TableHead => {
                self.in_table_head = false;
                self.close();
            }
            TagEnd::List(_) => {
                let loose = self.loose.pop().unwrap_or(false);
                self.close_implicit();
                if let Some(mut list) = self.stack.pop().map(|open| open.node) {
                    list.attrs.tight = Some(!loose);
                    self.add(list);
                }
            }
            TagEnd::CodeBlock => {
                if let Some(code) = self.stack.last_mut()
                    && let Some(text) = code.node.content.first_mut().and_then(|t| t.text.as_mut())
                    && text.ends_with('\n')
                {
                    text.pop();
                    if text.is_empty() {
                        code.node.content.clear();
                    }
                }
                self.close();
            }
            _ => self.close(),
        }
    }

    /// The item of a checklist: the box belongs to the item around the paragraph it stands in.
    fn check(&mut self, done: bool) {
        if let Some(item) = self
            .stack
            .iter_mut()
            .rev()
            .find(|open| open.node.kind == NodeKind::ListItem)
        {
            item.node.attrs.checked = Some(done);
        }
    }

    fn top_is(&self, kinds: &[NodeKind]) -> bool {
        self.stack
            .last()
            .is_some_and(|open| kinds.contains(&open.node.kind))
    }

    fn open(&mut self, node: Node) {
        self.close_implicit();
        self.stack.push(Open {
            node,
            implicit: false,
        });
    }

    fn close_implicit(&mut self) {
        if self.stack.last().is_some_and(|open| open.implicit) {
            self.pop();
        }
    }

    /// Closes the node of an end tag, and the paragraph the reader opened inside it.
    fn close(&mut self) {
        self.close_implicit();
        self.pop();
    }

    fn pop(&mut self) {
        if let Some(open) = self.stack.pop() {
            let mut node = open.node;
            let needs_paragraph = matches!(
                node.kind,
                NodeKind::ListItem | NodeKind::TableHeader | NodeKind::TableCell
            ) && node
                .content
                .first()
                .is_none_or(|first| first.kind != NodeKind::Paragraph);
            if needs_paragraph {
                node.content
                    .insert(0, Node::new(NodeKind::Paragraph, Vec::new()));
            }
            self.add(node);
        }
    }

    fn add(&mut self, node: Node) {
        let node = match node.kind {
            NodeKind::BulletList | NodeKind::OrderedList => {
                let mut list = node;
                if let Err(unheld) = as_checklist(&mut list) {
                    self.unheld = Some(unheld);
                }
                list
            }
            _ => node,
        };
        match self.stack.last_mut() {
            Some(parent) => parent.node.content.push(node),
            None => self.done.push(node),
        }
    }

    fn block(&mut self, node: Node) {
        self.close_implicit();
        self.add(node);
    }

    /// Text where it stands: the description of an image, the text of a code block, or text with
    /// the marks that are open.
    fn text(&mut self, text: &str) {
        if let Some(image) = &mut self.image {
            image.alt.push_str(text);
        } else if self.top_is(&[NodeKind::CodeBlock]) {
            if let Some(code) = self.stack.last_mut() {
                match code.node.content.first_mut().and_then(|t| t.text.as_mut()) {
                    Some(written) => written.push_str(text),
                    None => code.node.content.push(Node::text(text, Vec::new())),
                }
            }
        } else if !text.is_empty() {
            self.inline(Node::text(text, sorted(self.marks.clone())));
        }
    }

    /// Inline content goes into a paragraph; a text joins the text before it when the marks are
    /// the same.
    fn inline(&mut self, mut node: Node) {
        if self.top_is(&[
            NodeKind::ListItem,
            NodeKind::TableHeader,
            NodeKind::TableCell,
            NodeKind::Blockquote,
        ]) || self.stack.is_empty()
        {
            self.stack.push(Open {
                node: Node::new(NodeKind::Paragraph, Vec::new()),
                implicit: true,
            });
        }
        if node.kind != NodeKind::Text {
            node.marks = sorted(self.marks.clone());
        }
        let Some(parent) = self.stack.last_mut() else {
            return;
        };
        if node.kind == NodeKind::Text
            && let Some(last) = parent.node.content.last_mut()
            && last.kind == NodeKind::Text
            && last.marks == node.marks
            && let (Some(before), Some(more)) = (last.text.as_mut(), node.text.as_deref())
        {
            before.push_str(more);
            return;
        }
        parent.node.content.push(node);
    }

    fn finish(mut self) -> Result<Node, Unheld> {
        while !self.stack.is_empty() {
            self.pop();
        }
        if self.done.is_empty() {
            self.done.push(Node::new(NodeKind::Paragraph, Vec::new()));
        }
        match self.unheld {
            Some(unheld) => Err(unheld),
            None => Ok(Node::new(NodeKind::Doc, self.done)),
        }
    }
}

/// A list whose items all have a box is a checklist. A list where only some have one, or a
/// numbered checklist, cannot be held: the editor has no such list.
fn as_checklist(list: &mut Node) -> Result<(), Unheld> {
    let boxes = list
        .content
        .iter()
        .filter(|item| item.attrs.checked.is_some())
        .count();
    if boxes == 0 {
        return Ok(());
    }
    if boxes < list.content.len() || list.kind == NodeKind::OrderedList {
        return Err(Unheld::Other);
    }
    list.kind = NodeKind::TaskList;
    for item in &mut list.content {
        item.kind = NodeKind::TaskItem;
    }
    Ok(())
}

/// Marks in the order of the schema (`schema::MARKS`), as the editor keeps them.
fn sorted(mut marks: Vec<Mark>) -> Vec<Mark> {
    marks.sort_by_key(|mark| mark.kind);
    marks.dedup_by(|a, b| a.kind == b.kind);
    marks
}

fn non_empty(text: String) -> Option<String> {
    (!text.is_empty()).then_some(text)
}

fn heading_number(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}
