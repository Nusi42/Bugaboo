//! The previews and their limits (ATT-04, ADR-0032 §4): a picture and the first page of a PDF get a
//! small PNG, and a picture with too many pixels, a broken PDF and a file of another kind get none.

use image::ImageFormat;

use super::*;
use crate::fixtures::{PDF, picture, pretending_png};

/// The size of a PNG that was written.
fn size_of(png: &[u8]) -> (u32, u32) {
    let image = image::load_from_memory_with_format(png, ImageFormat::Png).unwrap();
    (image.width(), image.height())
}

#[test]
fn att_04_a_picture_gets_a_preview_that_fits_and_is_never_enlarged() {
    for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::Gif] {
        let big = render(PreviewKind::Image, &picture(2000, 1000, format)).unwrap();
        assert_eq!(
            size_of(&big),
            (PREVIEW_EDGE_PIXELS, PREVIEW_EDGE_PIXELS / 2),
            "{format:?}"
        );
        let small = render(PreviewKind::Image, &picture(100, 50, format)).unwrap();
        assert_eq!(size_of(&small), (100, 50), "{format:?}");
    }
}

#[test]
fn att_04_the_preview_is_the_content_not_the_name() {
    // A JPEG read as a picture, however it was named: the format is found from the bytes.
    let jpeg = picture(300, 200, ImageFormat::Jpeg);
    assert!(render(PreviewKind::Image, &jpeg).is_ok());
    // Something that is no picture gets none.
    assert_eq!(
        render(
            PreviewKind::Image,
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>"
        ),
        Err(PreviewRefusal::Unreadable)
    );
    assert_eq!(
        render(PreviewKind::Image, b""),
        Err(PreviewRefusal::Unreadable)
    );
}

#[test]
fn att_04_a_huge_image_is_refused_by_the_pixel_limit() {
    // The limit is on the size the header says, so the picture is never decoded.
    let over = u32::try_from(MAX_IMAGE_PIXELS / 1000 + 1).unwrap();
    assert_eq!(
        render(PreviewKind::Image, &pretending_png(1000, over)),
        Err(PreviewRefusal::TooManyPixels)
    );
    // A decompression bomb: a few bytes that say 100000 by 100000 pixels.
    let bomb = pretending_png(100_000, 100_000);
    assert!(bomb.len() < 100);
    assert_eq!(
        render(PreviewKind::Image, &bomb),
        Err(PreviewRefusal::TooManyPixels)
    );
    // At the limit it is only a broken picture, not a refused one.
    let at_the_limit = u32::try_from(MAX_IMAGE_PIXELS / 1000).unwrap();
    assert_eq!(
        render(PreviewKind::Image, &pretending_png(1000, at_the_limit)),
        Err(PreviewRefusal::Unreadable)
    );
}

#[test]
fn att_04_the_first_page_of_a_pdf_gets_a_preview() {
    let png = render(PreviewKind::Pdf, PDF).unwrap();
    // The page is drawn at twice its size (a small page is not blown up more than that).
    assert_eq!(size_of(&png), (400, 200));
    let page = image::load_from_memory_with_format(&png, ImageFormat::Png)
        .unwrap()
        .to_rgba8();
    assert_eq!(
        page.get_pixel(100, 100).0,
        [0, 0, 255, 255],
        "inside the blue rectangle"
    );
    assert_eq!(
        page.get_pixel(10, 10).0,
        [255, 255, 255, 255],
        "white paper"
    );
}

#[test]
fn att_04_a_broken_pdf_gets_no_preview() {
    for broken in [
        &b""[..],
        b"%PDF-1.4\nthis is not a document",
        b"%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 9 0 R >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n",
        &PDF[..PDF.len() / 2],
        &picture(10, 10, ImageFormat::Png),
    ] {
        assert_eq!(render(PreviewKind::Pdf, broken), Err(PreviewRefusal::Unreadable));
    }
}

#[test]
fn att_04_a_file_over_the_input_limit_is_not_read() {
    let big = vec![0_u8; usize::try_from(MAX_INPUT_BYTES).unwrap() + 1];
    assert_eq!(
        render(PreviewKind::Image, &big),
        Err(PreviewRefusal::TooLarge)
    );
}

#[test]
fn att_04_the_input_limit_is_the_biggest_file_the_settings_allow() {
    assert_eq!(MAX_INPUT_BYTES, 100 * MEGABYTE);
}

/// A standard input that cannot be read.
struct Broken;

impl Read for Broken {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("no"))
    }
}

#[test]
fn att_04_the_child_writes_a_png_or_answers_with_the_code_of_its_refusal() {
    let run = |kind, bytes: &[u8]| {
        let mut sent = Vec::new();
        (
            run_streams(ChildWork::Preview(kind), bytes, &mut sent),
            sent,
        )
    };
    let (code, sent) = run(PreviewKind::Image, &picture(50, 50, ImageFormat::Png));
    assert_eq!(code, 0);
    assert_eq!(size_of(&sent), (50, 50));

    let (code, sent) = run(PreviewKind::Image, &pretending_png(100_000, 100_000));
    assert_eq!(code, PreviewRefusal::TooManyPixels.exit_code());
    assert!(sent.is_empty(), "a refused file sends nothing");
    // A file the child cannot read at all is an error of the file system, not a refusal.
    assert_eq!(
        run_streams(ChildWork::Preview(PreviewKind::Pdf), Broken, Vec::new()),
        1
    );
}

#[test]
fn att_04_a_pdf_bomb_is_small_and_says_it_unpacks_to_a_gigabyte() {
    use crate::fixtures::pdf_bomb;
    let bomb = pdf_bomb(1024 * MEGABYTE);
    assert!(bomb.len() < 10 * 1024 * 1024, "{} bytes", bomb.len());
    assert!(bomb.starts_with(b"%PDF-"));
    // A small one of the same make is read as the library reads any PDF: it is not what breaks
    // the reader, only how much it unpacks.
    let small = pdf_bomb(MEGABYTE);
    assert!(small.len() < 100_000);
}

#[test]
fn att_04_the_pictures_and_pages_of_a_sample_differ_and_all_get_a_preview() {
    use crate::fixtures::{varied_pdf, varied_picture};
    let mut seen = std::collections::BTreeSet::new();
    for number in 0..40 {
        for (kind, bytes) in [
            (
                PreviewKind::Image,
                varied_picture(number, 160, 120, ImageFormat::Png),
            ),
            (
                PreviewKind::Image,
                varied_picture(number, 160, 120, ImageFormat::Jpeg),
            ),
            (PreviewKind::Pdf, varied_pdf(number)),
        ] {
            assert!(render(kind, &bytes).is_ok(), "{number} {kind:?}");
            assert!(seen.insert(bytes), "number {number} is a file seen before");
        }
    }
}

#[test]
fn doc_05_a_word_inside_a_pdf_is_read_by_the_child() {
    use crate::fixtures::text_pdf;
    let text = text_of(
        TextKind::Pdf,
        &text_pdf(&["Release checklist", "Rollback with Zephyr"]),
    )
    .unwrap();
    let words: Vec<&str> = text.split_whitespace().collect();
    assert_eq!(
        words,
        ["Release", "checklist", "Rollback", "with", "Zephyr"],
        "{text:?}"
    );
    // A PDF that draws no text has none; a broken one is refused.
    assert_eq!(
        text_of(TextKind::Pdf, &varied_pdf_zero()).unwrap().trim(),
        ""
    );
    assert_eq!(
        text_of(TextKind::Pdf, b"%PDF-1.4 not really"),
        Err(PreviewRefusal::Unreadable)
    );
}

/// A PDF with a rectangle and no text.
fn varied_pdf_zero() -> Vec<u8> {
    crate::fixtures::varied_pdf(0)
}

#[test]
fn doc_05_a_text_file_is_read_as_utf_8_and_nothing_else() {
    assert_eq!(
        text_of(TextKind::Plain, "\u{feff}Grüße aus Köln".as_bytes()).unwrap(),
        "Grüße aus Köln"
    );
    // Latin-1 is not guessed, and a file with a zero byte is no text.
    assert_eq!(
        text_of(TextKind::Plain, b"Gr\xfc\xdfe"),
        Err(PreviewRefusal::Unreadable)
    );
    assert_eq!(
        text_of(TextKind::Plain, b"text\0more"),
        Err(PreviewRefusal::Unreadable)
    );
}

#[test]
fn doc_05_the_text_of_a_file_stops_at_its_limit() {
    use bb_core::files::FILE_TEXT_MAX_BYTES;
    let most = usize::try_from(FILE_TEXT_MAX_BYTES).unwrap();
    // A text twice the limit, of characters of two bytes and one more byte first, so the limit
    // falls inside a character: that character is left out.
    let long = format!("a{}", "ä".repeat(most));
    let kept = text_of(TextKind::Plain, long.as_bytes()).unwrap();
    assert_eq!(kept.len(), most - 1);
    assert!(long.starts_with(&kept));
    // A PDF stops at the limit too: many lines of the same words.
    let line = "The quick brown fox jumps over the lazy dog again and again";
    let lines = vec![line; most / line.len() + 100];
    let read = text_of(TextKind::Pdf, &crate::fixtures::text_pdf(&lines)).unwrap();
    assert!(read.len() <= most, "{}", read.len());
    assert!(read.len() > most - line.len() - 2, "{}", read.len());
}

#[test]
fn doc_05_the_child_writes_the_text_or_answers_with_the_code_of_its_refusal() {
    let mut sent = Vec::new();
    let code = run_streams(
        ChildWork::Text(TextKind::Plain),
        &b"plain words"[..],
        &mut sent,
    );
    assert_eq!((code, sent.as_slice()), (0, &b"plain words"[..]));
    let mut sent = Vec::new();
    let code = run_streams(ChildWork::Text(TextKind::Plain), &b"\0"[..], &mut sent);
    assert_eq!(code, PreviewRefusal::Unreadable.exit_code());
    assert!(sent.is_empty());
}

#[test]
fn doc_05_the_child_keeps_no_control_character_but_line_breaks_and_tabs() {
    assert_eq!(
        text_of(TextKind::Plain, "a\u{1b}[1mb\u{7f}\u{9b}c\nd\te".as_bytes()).unwrap(),
        "a[1mbc\nd\te"
    );
}
