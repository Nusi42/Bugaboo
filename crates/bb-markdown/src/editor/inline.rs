//! Inline content to Markdown: marks, links, images, chips and line breaks, and the escaping of
//! text, which is where Markdown reads characters as markup.

use super::schema::{Attrs, Mark, MarkKind, Node, NodeKind};
use crate::render::MAIL_SCHEME;
use crate::tokens::{self, TokenKind};
use crate::urls;

/// What every character that Markdown reads as markup gets in front.
const ESCAPE: char = '\\';
/// Characters escaped wherever they stand in a text.
const ALWAYS_ESCAPED: [char; 5] = ['\\', '`', '[', ']', '~'];
/// Characters escaped unless spaces stand on both sides, where they cannot open or close anything
/// (in a table a `|` is always escaped).
const ESCAPED_NEAR_WORDS: [char; 2] = ['*', '|'];
/// Characters escaped at the start of a line, where they would start a block.
const LINE_START_ESCAPED: [char; 8] = ['#', '>', '-', '+', '=', ':', '*', '|'];

/// Where inline content stands: a heading and a cell of a table are one line.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Line {
    Many,
    One { in_table: bool, in_heading: bool },
}

/// Inline content as Markdown. The marks are opened in the order of the schema (a link outside,
/// code inside) and closed in the reverse order; spaces at the edge of a mark stand outside it,
/// where Markdown can read the mark.
pub(super) fn inline(nodes: &[Node], line: Line, image_hosts: &[String]) -> String {
    let pieces = pieces(&allowed(nodes, line, image_hosts));
    let mut out = Out::default();
    let mut open: Vec<Mark> = Vec::new();
    let mut code = String::new();
    for (at, piece) in pieces.iter().enumerate() {
        let keep = open
            .iter()
            .take_while(|mark| piece.marks.contains(mark))
            .count();
        while open.len() > keep {
            if let Some(mark) = open.pop() {
                close(&mark, &mut code, &mut out, line);
            }
        }
        let opening: Vec<&Mark> = piece
            .marks
            .iter()
            .filter(|mark| !open.contains(mark))
            .collect();
        for mark in opening {
            if mark.kind == MarkKind::Link && autolink(&pieces[at..], mark).is_some() {
                open.push(Mark::new(MarkKind::Link));
                continue;
            }
            open_mark(mark, &mut out);
            open.push(mark.clone());
        }
        if open.iter().any(|mark| mark.kind == MarkKind::Code) {
            code.push_str(&piece.literal());
            continue;
        }
        if let Some(address) = piece
            .marks
            .iter()
            .find(|mark| mark.kind == MarkKind::Link)
            .and_then(|mark| autolink(&pieces[at..], mark))
        {
            out.push_str(&format!("<{address}>"));
            continue;
        }
        let in_link = piece.marks.iter().any(|mark| mark.kind == MarkKind::Link);
        match &piece.content {
            Content::Text(text) => out.text(text, line, !in_link),
            Content::Chip(id) => out.push_str(id),
            Content::Break => out.push_str("\\\n"),
            Content::Image(attrs) => {
                out.push_str("![");
                out.text(attrs.alt.as_deref().unwrap_or_default(), line, false);
                out.push_str("](");
                out.push_str(&destination(
                    attrs.src.as_deref().unwrap_or_default(),
                    attrs.title.as_deref(),
                ));
                out.push(')');
            }
        }
    }
    while let Some(mark) = open.pop() {
        close(&mark, &mut code, &mut out, line);
    }
    out.text
}

/// The inline nodes without what the renderer would not show: a link whose address is not
/// allowed loses its mark, an image that may not be shown becomes its description, a line
/// break in a heading or a cell is a space.
fn allowed(nodes: &[Node], line: Line, image_hosts: &[String]) -> Vec<Node> {
    nodes
        .iter()
        .map(|node| {
            let mut node = node.clone();
            node.marks.retain(|mark| {
                mark.kind != MarkKind::Link
                    || urls::link_allowed(mark.attrs.href.as_deref().unwrap_or_default())
            });
            match node.kind {
                NodeKind::Image
                    if !urls::image_allowed(
                        node.attrs.src.as_deref().unwrap_or_default(),
                        image_hosts,
                    ) =>
                {
                    Node::text(node.attrs.alt.clone().unwrap_or_default(), node.marks)
                }
                NodeKind::HardBreak if line != Line::Many => Node::text(" ", node.marks),
                NodeKind::Text if line != Line::Many => {
                    Node::text(node.text_str().replace('\n', " "), node.marks)
                }
                _ => node,
            }
        })
        .filter(|node| node.kind != NodeKind::Text || !node.text_str().is_empty())
        .collect()
}

/// What a piece of inline content is.
#[derive(Clone)]
enum Content {
    Text(String),
    Chip(String),
    Break,
    Image(Attrs),
}

/// A run of inline content with one set of marks.
#[derive(Clone)]
struct Piece {
    marks: Vec<Mark>,
    content: Content,
}

impl Piece {
    /// The piece as it stands inside code: as it reads.
    fn literal(&self) -> String {
        match &self.content {
            Content::Text(text) | Content::Chip(text) => text.replace('\n', " "),
            Content::Break => " ".to_owned(),
            Content::Image(attrs) => attrs.alt.clone().unwrap_or_default(),
        }
    }
}

/// The pieces of inline content: spaces at the start and the end of a line are left out (Markdown
/// drops them), and the spaces at the edge of a marked text keep only the marks they share with
/// the content next to them, so they stand outside a mark that opens or closes there.
fn pieces(nodes: &[Node]) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::with_capacity(nodes.len());
    for node in nodes {
        let content = match node.kind {
            NodeKind::IssueChip => Content::Chip(node.attrs.id.clone().unwrap_or_default()),
            NodeKind::HardBreak => Content::Break,
            NodeKind::Image => Content::Image(node.attrs.clone()),
            _ => Content::Text(node.text_str().to_owned()),
        };
        // Texts with the same marks are one text: what a character means can depend on the next.
        if let (Some(last), Content::Text(more)) = (pieces.last_mut(), &content)
            && last.marks == node.marks
            && let Content::Text(text) = &mut last.content
        {
            text.push_str(more);
            continue;
        }
        pieces.push(Piece {
            marks: node.marks.clone(),
            content,
        });
    }
    trim_lines(&mut pieces);
    let mut split = Vec::with_capacity(pieces.len());
    for (at, piece) in pieces.iter().enumerate() {
        let Content::Text(text) = &piece.content else {
            split.push(piece.clone());
            continue;
        };
        if piece.marks.iter().any(|mark| mark.kind == MarkKind::Code) {
            split.push(piece.clone());
            continue;
        }
        let core = text.trim_matches(is_space);
        let before = &text[..text.len() - text.trim_start_matches(is_space).len()];
        let after = &text[text.trim_end_matches(is_space).len()..];
        let shared = |other: Option<&Piece>| -> Vec<Mark> {
            piece
                .marks
                .iter()
                .filter(|mark| other.is_some_and(|other| other.marks.contains(mark)))
                .cloned()
                .collect()
        };
        if core.is_empty() {
            split.push(Piece {
                marks: shared(at.checked_sub(1).and_then(|before| pieces.get(before))),
                content: Content::Text(text.clone()),
            });
            continue;
        }
        if !before.is_empty() {
            split.push(Piece {
                marks: shared(at.checked_sub(1).and_then(|before| pieces.get(before))),
                content: Content::Text(before.to_owned()),
            });
        }
        split.push(Piece {
            marks: piece.marks.clone(),
            content: Content::Text(core.to_owned()),
        });
        if !after.is_empty() {
            split.push(Piece {
                marks: shared(pieces.get(at + 1)),
                content: Content::Text(after.to_owned()),
            });
        }
    }
    split
}

/// Spaces and tabs, not line breaks: a line break is a soft break and stays.
fn is_space(c: char) -> bool {
    c == ' ' || c == '\t'
}

/// Leaves out the spaces at the start and the end of every line of the inline content, and the
/// line breaks at its start and its end: Markdown drops them.
fn trim_lines(pieces: &mut Vec<Piece>) {
    let mut line_start = true;
    for piece in pieces.iter_mut() {
        line_start = match &mut piece.content {
            Content::Text(text) => {
                let lines: Vec<&str> = text.split('\n').collect();
                let trimmed: Vec<&str> = lines
                    .iter()
                    .enumerate()
                    .map(|(number, line)| {
                        let line = if number > 0 || line_start {
                            line.trim_start_matches(is_space)
                        } else {
                            line
                        };
                        if number + 1 < lines.len() {
                            line.trim_end_matches(is_space)
                        } else {
                            line
                        }
                    })
                    .collect();
                let joined = trimmed.join("\n");
                let starts = (joined.is_empty() && line_start) || joined.ends_with('\n');
                *text = joined;
                starts
            }
            Content::Break => true,
            _ => false,
        };
    }
    let mut line_end = true;
    for piece in pieces.iter_mut().rev() {
        line_end = match &mut piece.content {
            Content::Text(text) => {
                if line_end {
                    *text = text.trim_end_matches(is_space).to_owned();
                }
                (text.is_empty() && line_end) || text.starts_with('\n')
            }
            Content::Break => true,
            _ => false,
        };
    }
    pieces.retain(|piece| !matches!(&piece.content, Content::Text(text) if text.is_empty()));
    while pieces
        .first()
        .is_some_and(|piece| matches!(piece.content, Content::Break))
    {
        pieces.remove(0);
    }
    while pieces
        .last()
        .is_some_and(|piece| matches!(piece.content, Content::Break))
    {
        pieces.pop();
    }
}

/// The address a link shows as its own words, written `<address>`: a link to the web whose words,
/// alone, are its address.
fn autolink(rest: &[Piece], link: &Mark) -> Option<String> {
    let href = link.attrs.href.as_deref()?;
    let piece = rest.first()?;
    let alone = rest
        .get(1)
        .is_none_or(|next| !next.marks.iter().any(|mark| mark == link));
    let Content::Text(text) = &piece.content else {
        return None;
    };
    let only_link = piece.marks.len() == 1 && link.attrs.title.is_none();
    let plain =
        !text.contains(|c: char| c.is_whitespace() || c.is_control() || c == '<' || c == '>');
    let web = urls::is_web_or_mail(href) && !href.starts_with(MAIL_SCHEME);
    (alone && only_link && plain && web && text == href).then(|| text.clone())
}

fn open_mark(mark: &Mark, out: &mut Out) {
    match mark.kind {
        MarkKind::Link => out.push('['),
        MarkKind::Bold => out.push_str("**"),
        MarkKind::Italic => out.push('*'),
        MarkKind::Strike => out.push_str("~~"),
        MarkKind::Code => {}
    }
}

fn close(mark: &Mark, code: &mut String, out: &mut Out, line: Line) {
    match mark.kind {
        // A link that was written as `<address>` has nothing to close.
        MarkKind::Link if mark.attrs.href.is_none() => {}
        MarkKind::Link => {
            out.push_str("](");
            out.push_str(&destination(
                mark.attrs.href.as_deref().unwrap_or_default(),
                mark.attrs.title.as_deref(),
            ));
            out.push(')');
        }
        MarkKind::Bold => out.push_str("**"),
        MarkKind::Italic => out.push('*'),
        MarkKind::Strike => out.push_str("~~"),
        MarkKind::Code => {
            let in_table = matches!(line, Line::One { in_table: true, .. });
            out.push_str(&code_span(code, in_table));
            code.clear();
        }
    }
}

/// The address and the title of a link or an image, between its brackets.
fn destination(address: &str, title: Option<&str>) -> String {
    let mut out = String::new();
    for c in address.chars() {
        if matches!(c, '(' | ')' | '<' | '>') {
            out.push(ESCAPE);
        }
        out.push(c);
    }
    if let Some(title) = title {
        out.push_str(" \"");
        for c in title.chars() {
            if matches!(c, '"' | '\\') {
                out.push(ESCAPE);
            }
            out.push(if c == '\n' { ' ' } else { c });
        }
        out.push('"');
    }
    out
}

/// Code in a line, between as many backticks as it needs: one more than its longest run.
fn code_span(code: &str, in_table: bool) -> String {
    if code.is_empty() {
        return String::new();
    }
    let ticks = "`".repeat(longest_run(code, '`') + 1);
    let pad = code.starts_with('`')
        || code.ends_with('`')
        || (code.starts_with(' ') && code.ends_with(' ') && code.trim() != "");
    let pad = if pad { " " } else { "" };
    let code = if in_table {
        code.replace('|', "\\|")
    } else {
        code.to_owned()
    };
    format!("{ticks}{pad}{code}{pad}{ticks}")
}

pub(super) fn longest_run(text: &str, of: char) -> usize {
    let mut longest = 0;
    let mut run = 0;
    for c in text.chars() {
        run = if c == of { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    longest
}

/// The Markdown being written, which knows where its lines start.
#[derive(Default)]
struct Out {
    text: String,
}

impl Out {
    fn push(&mut self, c: char) {
        self.text.push(c);
    }

    fn push_str(&mut self, text: &str) {
        self.text.push_str(text);
    }

    fn at_line_start(&self) -> bool {
        self.text.is_empty() || self.text.ends_with('\n')
    }

    /// A text, escaped where Markdown would read it as markup. `tokens` says whether an issue ID in
    /// it must be kept from becoming a chip (outside a link, where the renderer finds them).
    fn text(&mut self, text: &str, line: Line, tokens: bool) {
        let id_dashes: Vec<usize> = if tokens {
            tokens::find(text, 0, usize::MAX)
                .into_iter()
                .filter(|token| token.kind == TokenKind::IssueId)
                .filter_map(|token| {
                    text[token.start..token.end]
                        .find('-')
                        .map(|at| token.start + at)
                })
                .collect()
        } else {
            Vec::new()
        };
        let in_heading = matches!(
            line,
            Line::One {
                in_heading: true,
                ..
            }
        );
        let in_table = matches!(line, Line::One { in_table: true, .. });
        let chars: Vec<(usize, char)> = text.char_indices().collect();
        for (number, &(at, c)) in chars.iter().enumerate() {
            let before = self.text.chars().next_back();
            let next = chars.get(number + 1).map(|&(_, next)| next);
            let line_start = self.at_line_start();
            let near_word =
                !(before.is_none_or(char::is_whitespace) && next.is_none_or(char::is_whitespace));
            let escape = ALWAYS_ESCAPED.contains(&c)
                || (ESCAPED_NEAR_WORDS.contains(&c) && (near_word || in_table))
                || id_dashes.contains(&at)
                || (in_heading && c == '#')
                || (line_start && LINE_START_ESCAPED.contains(&c))
                || (c == '_'
                    && !(before.is_some_and(char::is_alphanumeric)
                        && next.is_some_and(char::is_alphanumeric)))
                || (c == '<' && next.is_some_and(|n| n.is_ascii_alphabetic() || "/!?".contains(n)))
                || (c == '&' && starts_entity(&text[at + 1..]))
                || (matches!(c, '.' | ')') && ends_a_number_at_line_start(&self.text));
            if escape {
                self.text.push(ESCAPE);
            }
            self.text.push(c);
        }
    }
}

/// Whether the text after a `&` would make it a character reference (`&amp;`, `&#38;`).
fn starts_entity(rest: &str) -> bool {
    let name_end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '#'))
        .unwrap_or(rest.len());
    name_end > 0 && rest[name_end..].starts_with(';')
}

/// Whether the line written so far is only digits, which a `.` or `)` would make an item.
fn ends_a_number_at_line_start(written: &str) -> bool {
    let line = written.rsplit('\n').next().unwrap_or(written);
    !line.is_empty() && line.chars().all(|c| c.is_ascii_digit())
}
