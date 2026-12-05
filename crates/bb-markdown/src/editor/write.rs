//! The editor's document to Markdown: the one writer, and the one normal form of a page.
//!
//! Every block is written one way: headings with `#`, code between fences, lists with `-` (or `*`
//! for a list right after another, which would join it otherwise) and `1.` (or `1)`), a line of
//! three dashes, tables with a line of dashes under their first row and no alignment (the
//! renderer shows none). Blocks are apart by an empty line, the items of a tight list are not.
//! Text is escaped where Markdown would read it as something else, and only there, so a sentence
//! that was typed stays readable as Markdown. What Markdown cannot say is said as near as it can:
//! a line break in a heading or a cell is a space, an empty paragraph is left out, and a link or an
//! image whose address the renderer would not show keeps only its words.

use super::inline::{Line, inline, longest_run};
use super::schema::{Node, NodeKind};

/// The marker of a bullet list, and of a bullet list right after another.
const BULLETS: [char; 2] = ['-', '*'];
/// What follows the number of an item of a numbered list, and of a numbered list after another.
const NUMBER_ENDS: [char; 2] = ['.', ')'];
/// The fewest backticks of a fence of code.
const FENCE_LENGTH: usize = 3;
/// The line of a horizontal line.
const RULE: &str = "---";

/// Markdown of the document, with the image hosts of the organization (the setting
/// `content.image-hosts`) for the images it may keep.
pub(super) fn markdown(document: &Node, image_hosts: &[String]) -> String {
    Writer { image_hosts }.blocks(&document.content, false)
}

struct Writer<'a> {
    image_hosts: &'a [String],
}

impl Writer<'_> {
    /// Blocks, apart by an empty line, or by a line break in a tight list. Inline content that
    /// stands among blocks (a piece that was copied) is a paragraph.
    fn blocks(&self, nodes: &[Node], tight: bool) -> String {
        let mut written: Vec<String> = Vec::new();
        let mut previous: Option<NodeKind> = None;
        let mut alternate = false;
        let mut run: Vec<Node> = Vec::new();
        let flush = |run: &mut Vec<Node>, written: &mut Vec<String>| {
            if !run.is_empty() {
                let text = inline(run, Line::Many, self.image_hosts);
                if !text.is_empty() {
                    written.push(text);
                }
                run.clear();
            }
        };
        for node in nodes {
            if is_inline(node.kind) {
                run.push(node.clone());
                continue;
            }
            flush(&mut run, &mut written);
            let family = list_family(node.kind);
            alternate = family.is_some() && family == previous.and_then(list_family) && !alternate;
            if let Some(text) = self.block(node, alternate) {
                written.push(text);
                previous = Some(node.kind);
            }
        }
        flush(&mut run, &mut written);
        written.join(if tight { "\n" } else { "\n\n" })
    }

    fn block(&self, node: &Node, alternate: bool) -> Option<String> {
        let text = match node.kind {
            NodeKind::Paragraph => inline(&node.content, Line::Many, self.image_hosts),
            NodeKind::Heading => {
                let level = node.attrs.level.unwrap_or(1).clamp(1, 4);
                let text = inline(
                    &node.content,
                    Line::One {
                        in_table: false,
                        in_heading: true,
                    },
                    self.image_hosts,
                );
                let marks = "#".repeat(usize::from(level));
                if text.is_empty() {
                    marks
                } else {
                    format!("{marks} {text}")
                }
            }
            NodeKind::Blockquote => quoted(&self.blocks(&node.content, false)),
            NodeKind::CodeBlock => code_block(node),
            NodeKind::HorizontalRule => RULE.to_owned(),
            NodeKind::BulletList | NodeKind::TaskList | NodeKind::OrderedList => {
                self.list(node, alternate)
            }
            NodeKind::ListItem | NodeKind::TaskItem => {
                self.item(&format!("{}", BULLETS[0]), node, false)
            }
            NodeKind::Table => self.table(&node.content),
            NodeKind::TableRow => self.table(std::slice::from_ref(node)),
            _ => self.blocks(&node.content, false),
        };
        (!text.is_empty()).then_some(text)
    }

    fn list(&self, list: &Node, alternate: bool) -> String {
        // A list is loose only through the paragraphs of its items: without one it reads as tight.
        let has_paragraph = list.content.iter().any(|item| {
            item.content.iter().any(|block| {
                block.kind == NodeKind::Paragraph
                    && !inline(&block.content, Line::Many, self.image_hosts).is_empty()
            })
        });
        let tight = (list.attrs.tight.unwrap_or(true) || !has_paragraph)
            && list.content.iter().all(|item| self.can_be_tight(item));
        let bullet = BULLETS[usize::from(alternate)];
        let number_end = NUMBER_ENDS[usize::from(alternate)];
        let mut number = list.attrs.start.unwrap_or(1);
        let items: Vec<String> = list
            .content
            .iter()
            .map(|item| {
                let marker = if list.kind == NodeKind::OrderedList {
                    let marker = format!("{number}{number_end}");
                    number += 1;
                    marker
                } else {
                    bullet.to_string()
                };
                self.item(&marker, item, tight)
            })
            .collect();
        items.join(if tight { "\n" } else { "\n\n" })
    }

    /// Whether the blocks of an item can follow each other without an empty line: a line of
    /// dashes right after a paragraph would make it a heading, and a table, a numbered list that
    /// does not start at one or a list whose first item is empty cannot interrupt a paragraph.
    fn can_be_tight(&self, item: &Node) -> bool {
        item.content.windows(2).all(|pair| {
            let first_item_empty = || {
                pair[1].kind != NodeKind::TaskList
                    && pair[1]
                        .content
                        .first()
                        .and_then(|item| item.content.first())
                        .is_none_or(|first| {
                            first.kind != NodeKind::Paragraph
                                || inline(&first.content, Line::Many, self.image_hosts).is_empty()
                        })
            };
            pair[0].kind != NodeKind::Paragraph
                || match pair[1].kind {
                    NodeKind::HorizontalRule | NodeKind::Table => false,
                    NodeKind::OrderedList => {
                        pair[1].attrs.start.unwrap_or(1) == 1 && !first_item_empty()
                    }
                    NodeKind::BulletList | NodeKind::TaskList => !first_item_empty(),
                    _ => true,
                }
        })
    }

    /// One item: the marker and its first paragraph on one line, the rest below it, indented as far
    /// as the text after the marker.
    fn item(&self, marker: &str, item: &Node, tight: bool) -> String {
        let indent = format!("{} ", " ".repeat(marker.chars().count()));
        let task = match (item.kind, item.attrs.checked) {
            (NodeKind::TaskItem, Some(true)) => " [x]",
            (NodeKind::TaskItem, _) => " [ ]",
            _ => "",
        };
        // An empty paragraph says nothing in Markdown: the first paragraph with words stands on
        // the line of the marker.
        let content: Vec<Node> = item
            .content
            .iter()
            .filter(|block| {
                block.kind != NodeKind::Paragraph
                    || !inline(&block.content, Line::Many, self.image_hosts).is_empty()
            })
            .cloned()
            .collect();
        let (first, rest) = match content.split_first() {
            Some((first, rest)) if first.kind == NodeKind::Paragraph => {
                (inline(&first.content, Line::Many, self.image_hosts), rest)
            }
            _ => (String::new(), content.as_slice()),
        };
        let mut out = format!("{marker}{task}");
        // A box with nothing after it is a box only when a space follows it.
        if !first.is_empty() || !task.is_empty() {
            out.push(' ');
        }
        if !first.is_empty() {
            out.push_str(&indented(&first, &indent));
        }
        let body = self.blocks(rest, tight);
        if !body.is_empty() {
            out.push_str(if first.is_empty() || tight {
                "\n"
            } else {
                "\n\n"
            });
            out.push_str(&indent);
            out.push_str(&indented(&body, &indent));
        }
        out
    }

    fn table(&self, rows: &[Node]) -> String {
        let cells = |row: &Node| -> Vec<String> {
            row.content
                .iter()
                .map(|cell| {
                    let content: Vec<Node> = cell
                        .content
                        .iter()
                        .flat_map(|block| block.content.iter().cloned())
                        .collect();
                    inline(
                        &content,
                        Line::One {
                            in_table: true,
                            in_heading: false,
                        },
                        self.image_hosts,
                    )
                })
                .collect()
        };
        let Some((head, body)) = rows.split_first() else {
            return String::new();
        };
        let head = cells(head);
        let columns = head.len().max(1);
        let line = |mut cells: Vec<String>| {
            cells.resize(columns, String::new());
            let mut text = String::from("|");
            for cell in cells {
                text.push(' ');
                text.push_str(&cell);
                if !cell.is_empty() {
                    text.push(' ');
                }
                text.push('|');
            }
            text
        };
        let mut lines = vec![line(head), line(vec![RULE.to_owned(); columns])];
        lines.extend(body.iter().map(|row| line(cells(row))));
        lines.join("\n")
    }
}

fn code_block(node: &Node) -> String {
    let text: String = node.content.iter().map(Node::text_str).collect();
    let language = node.attrs.language.as_deref().unwrap_or_default();
    let mark = if language.contains('`') { '~' } else { '`' };
    let fence = mark
        .to_string()
        .repeat(FENCE_LENGTH.max(longest_run(&text, mark) + 1));
    if text.is_empty() {
        format!("{fence}{language}\n{fence}")
    } else {
        format!("{fence}{language}\n{text}\n{fence}")
    }
}

/// Every line after the first indented by `indent`; empty lines stay empty.
fn indented(text: &str, indent: &str) -> String {
    text.split('\n')
        .enumerate()
        .map(|(number, line)| {
            if number == 0 || line.is_empty() {
                line.to_owned()
            } else {
                format!("{indent}{line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn quoted(text: &str) -> String {
    text.split('\n')
        .map(|line| {
            if line.is_empty() {
                ">".to_owned()
            } else {
                format!("> {line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn is_inline(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Text | NodeKind::HardBreak | NodeKind::Image | NodeKind::IssueChip
    )
}

/// Lists that Markdown joins when one follows the other with the same marker.
fn list_family(kind: NodeKind) -> Option<u8> {
    match kind {
        NodeKind::BulletList | NodeKind::TaskList => Some(0),
        NodeKind::OrderedList => Some(1),
        _ => None,
    }
}
