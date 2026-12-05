//! DOC-01, SEC-13: Markdown to the page editor's document and back changes nothing.

use bb_markdown::editor::schema::{Attrs, Mark, MarkKind, Node, NodeKind};
use bb_markdown::editor::{Opened, Unheld, markdown, open};
use proptest::prelude::*;

// Used by the library and the other tests only (`unused_crate_dependencies`).
use html5ever as _;
use pulldown_cmark as _;
use serde as _;

/// The image hosts of the cases: one host besides our own origin.
fn hosts() -> Vec<String> {
    vec!["images.example.com".to_owned()]
}

/// The document of `text`, if the editor can hold it.
fn document(text: &str) -> Option<Node> {
    match open(text, &hosts()) {
        Opened::Document { document } => Some(*document),
        Opened::Unheld { .. } => None,
    }
}

fn unheld(text: &str) -> Option<Unheld> {
    match open(text, &hosts()) {
        Opened::Document { .. } => None,
        Opened::Unheld { unheld } => Some(unheld),
    }
}

/// Markdown, read into the editor and written again.
fn again(text: &str) -> Option<String> {
    document(text).map(|document| markdown(&document, &hosts()))
}

#[test]
fn doc_01_a_text_in_the_normal_form_comes_back_byte_for_byte() {
    for text in [
        "",
        "# Title\n\nSome *emphasis*, **strong**, ~~gone~~ and `code`.",
        "## Steps\n\n1. one\n2. two\n\n- a\n- b\n  - c",
        "- [ ] write the plan\n- [x] ask WEB-142",
        "> quoted\n>\n> two",
        "```rust\nfn main() {}\n```",
        "| Name | Owner |\n| --- | --- |\n| Login | Ana |",
        "a snake_case word, 3 * 4 and a | pipe",
        "line one\\\nline two",
        "see [the docs](https://example.com \"Docs\") and <https://example.com>",
        "![a picture](/files/a.png) and ![another](https://images.example.com/b.png)",
        "---",
        "WEB-142 and WEB\\-143 and @ana",
        "1\\. not a list",
        "- a\n\n- b",
        "- a\n\n* b",
    ] {
        assert_eq!(again(text).as_deref(), Some(text), "{text:?}");
    }
}

#[test]
fn doc_01_other_spellings_come_back_in_the_one_normal_form() {
    for (text, normal) in [
        ("Title\n=====", "# Title"),
        ("* a\n* b", "- a\n- b"),
        ("1) a", "1. a"),
        ("__strong__ _em_", "**strong** *em*"),
        ("    indented", "```\nindented\n```"),
        ("[a][r]\n\n[r]: /x", "[a](/x)"),
        ("| a |\n|:--|\n| b |", "| a |\n| --- |\n| b |"),
        ("a  \nb", "a\\\nb"),
        ("&amp; &copy;", "& \u{a9}"),
    ] {
        assert_eq!(again(text).as_deref(), Some(normal), "{text:?}");
    }
}

#[test]
fn doc_01_a_text_the_editor_cannot_hold_opens_as_text_and_is_saved_as_it_is() {
    assert_eq!(unheld("a <b>bold</b> word"), Some(Unheld::RawHtml));
    assert_eq!(unheld("<div>\nblock\n</div>"), Some(Unheld::RawHtml));
    assert_eq!(
        unheld("a note[^1]\n\n[^1]: the note"),
        Some(Unheld::Footnote)
    );
    assert_eq!(unheld("##### Deep"), Some(Unheld::HeadingLevel));
    assert_eq!(unheld("- [ ] a box\n- no box"), Some(Unheld::Other));
    assert_eq!(unheld("1. [ ] numbered box"), Some(Unheld::Other));
    assert_eq!(
        unheld("![x](https://evil.example/x.png)"),
        Some(Unheld::Other)
    );
    assert_eq!(unheld("[x](javascript:alert(1))"), Some(Unheld::Other));
    assert_eq!(unheld("a [^1] that is no footnote"), None);
}

#[test]
fn doc_04_an_issue_id_is_a_chip_and_an_escaped_one_stays_text() {
    let paragraph = &document("see WEB-142, not WEB\\-143").unwrap().content[0];
    let kinds: Vec<NodeKind> = paragraph.content.iter().map(|node| node.kind).collect();
    assert_eq!(kinds, [NodeKind::Text, NodeKind::IssueChip, NodeKind::Text]);
    assert_eq!(paragraph.content[1].attrs.id.as_deref(), Some("WEB-142"));
    assert_eq!(paragraph.content[2].text.as_deref(), Some(", not WEB-143"));
}

#[test]
fn doc_01_a_list_keeps_whether_it_is_tight() {
    assert_eq!(
        document("- a\n- b").unwrap().content[0].attrs.tight,
        Some(true)
    );
    assert_eq!(
        document("- a\n\n- b").unwrap().content[0].attrs.tight,
        Some(false)
    );
}

#[test]
fn sec_13_what_the_editor_sends_is_written_without_html_or_forbidden_addresses() {
    let link = |href: &str| Mark {
        kind: MarkKind::Link,
        attrs: Attrs {
            href: Some(href.to_owned()),
            ..Attrs::default()
        },
    };
    let image = |src: &str| {
        Node::new(NodeKind::Image, Vec::new()).with(Attrs {
            src: Some(src.to_owned()),
            alt: Some("x".to_owned()),
            ..Attrs::default()
        })
    };
    let document = Node::new(
        NodeKind::Doc,
        vec![Node::new(
            NodeKind::Paragraph,
            vec![
                Node::text("<script>alert(1)</script> &amp; ", Vec::new()),
                Node::text("click", vec![link("javascript:alert(1)")]),
                image("https://evil.example/x.png"),
                Node::text(" <img src=x onerror=alert(1)>", Vec::new()),
            ],
        )],
    );
    let written = markdown(&document, &hosts());
    assert_eq!(
        written,
        "\\<script>alert(1)\\</script> \\&amp; clickx \\<img src=x onerror=alert(1)>"
    );
    assert_eq!(unheld(&written), None);
}

/// Words of the generated texts: letters, digits and the characters Markdown reads as markup.
fn word() -> impl Strategy<Value = String> {
    prop_oneof![
        "[a-zA-Z0-9]{1,8}",
        "[a-z]{1,4}[_*#&<>|~`\\[\\]\\\\!.:+=-][a-z]{1,4}",
        Just("snake_case".to_owned()),
        Just("3 * 4".to_owned()),
        Just("a&amp;b".to_owned()),
        Just("<b>".to_owned()),
        Just("1.".to_owned()),
        Just("- dash".to_owned()),
        Just("#".to_owned()),
    ]
}

fn marks() -> impl Strategy<Value = Vec<Mark>> {
    (any::<bool>(), any::<bool>(), any::<bool>(), 0..4_u8).prop_map(
        |(bold, italic, strike, other)| {
            let mut marks = Vec::new();
            if other == 0 {
                marks.push(Mark {
                    kind: MarkKind::Link,
                    attrs: Attrs {
                        href: Some("https://example.com/a".to_owned()),
                        ..Attrs::default()
                    },
                });
            }
            for (on, kind) in [
                (bold, MarkKind::Bold),
                (italic, MarkKind::Italic),
                (strike, MarkKind::Strike),
            ] {
                if on {
                    marks.push(Mark::new(kind));
                }
            }
            if other == 1 {
                marks.push(Mark::new(MarkKind::Code));
            }
            marks
        },
    )
}

/// A line of inline content: words with marks, apart by spaces, chips and line breaks.
fn inline() -> impl Strategy<Value = Vec<Node>> {
    let piece = prop_oneof![
        6 => (prop::collection::vec(word(), 1..4), marks())
            .prop_map(|(words, marks)| Node::text(words.join(" "), marks)),
        1 => "[A-Z]{2,4}-[1-9][0-9]{0,3}".prop_map(|id| {
            Node::new(NodeKind::IssueChip, Vec::new()).with(Attrs { id: Some(id), ..Attrs::default() })
        }),
        1 => Just(Node::new(NodeKind::Image, Vec::new()).with(Attrs {
            src: Some("/files/a.png".to_owned()),
            alt: Some("a picture".to_owned()),
            ..Attrs::default()
        })),
        1 => Just(Node::new(NodeKind::HardBreak, Vec::new())),
    ];
    prop::collection::vec((piece, any::<bool>()), 1..6).prop_map(|pieces| {
        let mut nodes: Vec<Node> = Vec::new();
        for (piece, joined) in pieces {
            // A text with one mark may touch a text without marks when both sides are letters or
            // digits (`**bold**text`); anything else stands apart by a space. Markdown cannot say
            // more: a closing `*` after another mark's closing `~~` and before a letter is no
            // closing (CommonMark's rule of flanking), so `*~~a~~*b` cannot be written at all.
            let simple = |node: &Node| {
                node.marks.is_empty()
                    || (node.marks.len() == 1
                        && !matches!(node.marks[0].kind, MarkKind::Code | MarkKind::Link))
            };
            let touches = joined
                && piece.kind == NodeKind::Text
                && nodes.last().is_some_and(|last| {
                    last.kind == NodeKind::Text
                        && simple(last)
                        && simple(&piece)
                        && (last.marks.is_empty() || piece.marks.is_empty())
                        && last.text_str().ends_with(char::is_alphanumeric)
                        && piece.text_str().starts_with(char::is_alphanumeric)
                });
            if !nodes.is_empty() && !touches {
                nodes.push(Node::text(" ", Vec::new()));
            }
            nodes.push(piece);
        }
        nodes
    })
}

fn paragraph() -> impl Strategy<Value = Node> {
    inline().prop_map(|content| Node::new(NodeKind::Paragraph, content))
}

fn leaf_block() -> impl Strategy<Value = Node> {
    prop_oneof![
        4 => paragraph(),
        1 => (1..=4_u8, inline()).prop_map(|(level, content)| {
            Node::new(NodeKind::Heading, content).with(Attrs { level: Some(level), ..Attrs::default() })
        }),
        1 => ("[a-z`~ \n]{0,20}", prop::option::of("[a-z]{1,6}")).prop_map(|(code, language)| {
            let content = if code.is_empty() { Vec::new() } else { vec![Node::text(code, Vec::new())] };
            Node::new(NodeKind::CodeBlock, content).with(Attrs { language, ..Attrs::default() })
        }),
        1 => Just(Node::new(NodeKind::HorizontalRule, Vec::new())),
        1 => (1..4_usize, 1..4_usize, inline()).prop_map(|(columns, rows, content)| {
            let cell = |kind| Node::new(kind, vec![Node::new(NodeKind::Paragraph, content.clone())]);
            let row = |kind| Node::new(NodeKind::TableRow, (0..columns).map(|_| cell(kind)).collect());
            let mut table = vec![row(NodeKind::TableHeader)];
            table.extend((0..rows).map(|_| row(NodeKind::TableCell)));
            Node::new(NodeKind::Table, table)
        }),
    ]
}

fn block() -> impl Strategy<Value = Node> {
    leaf_block().prop_recursive(3, 24, 4, |inner| {
        let item = (paragraph(), prop::collection::vec(inner.clone(), 0..2))
            .prop_map(|(first, rest)| {
                let mut content = vec![first];
                content.extend(rest);
                content
            })
            .boxed();
        prop_oneof![
            prop::collection::vec(inner.clone(), 1..3)
                .prop_map(|content| Node::new(NodeKind::Blockquote, content)),
            (
                prop::collection::vec(item.clone(), 1..3),
                any::<bool>(),
                0..3_u8,
                1..20_u64
            )
                .prop_map(|(items, tight, kind, start)| {
                    let (list, item_kind) = match kind {
                        0 => (NodeKind::BulletList, NodeKind::ListItem),
                        1 => (NodeKind::OrderedList, NodeKind::ListItem),
                        _ => (NodeKind::TaskList, NodeKind::TaskItem),
                    };
                    let items = items
                        .into_iter()
                        .enumerate()
                        .map(|(at, content)| {
                            let checked = (item_kind == NodeKind::TaskItem).then_some(at % 2 == 0);
                            Node::new(item_kind, content).with(Attrs {
                                checked,
                                ..Attrs::default()
                            })
                        })
                        .collect();
                    Node::new(list, items).with(Attrs {
                        tight: Some(tight),
                        start: (list == NodeKind::OrderedList).then_some(start),
                        ..Attrs::default()
                    })
                }),
        ]
    })
}

fn page() -> impl Strategy<Value = Node> {
    prop::collection::vec(block(), 1..5).prop_map(|content| Node::new(NodeKind::Doc, content))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    /// A text of the schema in the normal form (the writer's text of a generated document) goes
    /// into the editor and comes back the same, byte for byte, and reads as the same document.
    #[test]
    fn doc_01_markdown_to_the_editor_and_back_changes_nothing(page in page()) {
        let text = markdown(&page, &hosts());
        let read = match open(&text, &hosts()) {
            Opened::Document { document } => *document,
            Opened::Unheld { unheld } => {
                return Err(TestCaseError::fail(format!("{text:?} cannot be held: {unheld:?}")));
            }
        };
        let written = markdown(&read, &hosts());
        prop_assert_eq!(&written, &text);
        prop_assert_eq!(open(&written, &hosts()), Opened::Document { document: Box::new(read) });
    }

    /// Whatever text a document holds (typed, pasted or sent by a hostile page), its Markdown has no
    /// raw HTML: the renderer shows it as the text it was.
    #[test]
    fn sec_13_any_text_of_a_document_is_written_without_html(
        texts in prop::collection::vec("[<>&/!?a-z=\"' \n\\\\`*_\\[\\]()#-]{0,24}", 1..4),
    ) {
        let content = texts
            .into_iter()
            .filter(|text| !text.is_empty())
            .map(|text| Node::text(text, Vec::new()))
            .collect();
        let document = Node::new(NodeKind::Doc, vec![Node::new(NodeKind::Paragraph, content)]);
        let written = markdown(&document, &hosts());
        prop_assert_ne!(unheld(&written), Some(Unheld::RawHtml), "{:?}", written);
    }
}
