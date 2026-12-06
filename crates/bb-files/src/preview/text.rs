//! The text of a file for search (DOC-05, ADR-0016, amendment 2026-12-04), read in the child
//! process of the previews with its limits, never by the server: the text a PDF draws, read by the
//! library of the previews (`hayro`), or a file of no known type decoded as UTF-8 (other encodings
//! are not guessed). Both stop at [`FILE_TEXT_MAX_BYTES`]. A PDF is read for what it draws: its
//! pictures are never decoded, so a picture that unpacks to gigabytes costs nothing here.

use bb_core::files::{FILE_TEXT_MAX_BYTES, TextKind};
use hayro::hayro_interpret::font::GlyphRun;
use hayro::hayro_interpret::hayro_cmap::BfString;
use hayro::hayro_interpret::{
    BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps,
    InterpreterCache, InterpreterSettings, SoftMask, TransformExt as _, interpret_page,
};
use hayro::hayro_syntax::Pdf;
use hayro::kurbo::{BezPath, Rect};

use super::PreviewRefusal;

/// The most text the child keeps, as a length in memory.
fn most() -> usize {
    usize::try_from(FILE_TEXT_MAX_BYTES).unwrap_or(usize::MAX)
}

/// The text of the file in `bytes`, at most [`FILE_TEXT_MAX_BYTES`] of it.
///
/// # Errors
/// [`PreviewRefusal::Unreadable`] for a PDF that cannot be read, or a file that is not UTF-8 text.
pub(super) fn read(kind: TextKind, bytes: &[u8]) -> Result<String, PreviewRefusal> {
    match kind {
        TextKind::Plain => plain(bytes),
        TextKind::Pdf => pdf(bytes),
    }
}

/// The text without its control characters (C0 and C1) but line breaks and tabs: a glyph of a PDF
/// can say it is a zero byte or an escape, and the text is stored and shown as words. The one rule
/// of it: the child keeps to it, and the server again for what a child sends.
#[must_use]
pub(super) fn without_controls(text: &str) -> String {
    text.chars()
        .filter(|character| !character.is_control() || matches!(character, '\n' | '\t'))
        .collect()
}

/// The text of a plain-text file: UTF-8 without its byte-order mark, cut at the limit. A file that
/// holds a zero byte is no text, whatever else it holds.
fn plain(bytes: &[u8]) -> Result<String, PreviewRefusal> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    if bytes.contains(&0) {
        return Err(PreviewRefusal::Unreadable);
    }
    // A character that the limit cuts in two is left out, not taken as an error.
    let kept = &bytes[..bytes.len().min(most())];
    match std::str::from_utf8(kept) {
        Ok(text) => Ok(without_controls(text)),
        Err(error) if error.error_len().is_none() => Ok(without_controls(
            &String::from_utf8_lossy(&kept[..error.valid_up_to()]),
        )),
        Err(_) => Err(PreviewRefusal::Unreadable),
    }
}

/// The text the pages of a PDF draw, page after page, until the limit.
fn pdf(bytes: &[u8]) -> Result<String, PreviewRefusal> {
    let pdf = Pdf::new(bytes.to_vec()).map_err(|_| PreviewRefusal::Unreadable)?;
    let cache = InterpreterCache::new();
    let mut device = TextDevice::default();
    for page in pdf.pages().iter() {
        if device.full {
            break;
        }
        let mut context = Context::new(
            page.initial_transform(true).to_kurbo(),
            Rect::new(0.0, 0.0, 1.0, 1.0),
            &cache,
            page.xref(),
            InterpreterSettings::default(),
        );
        interpret_page(page, &mut context, &mut device);
        device.end_line();
    }
    Ok(device.text)
}

/// A device of the interpreter that keeps the characters of the text it is asked to draw and
/// nothing else: a run of glyphs is a word or more, and a space stands between two runs.
#[derive(Default)]
struct TextDevice {
    text: String,
    /// The limit is reached: what comes later is not kept.
    full: bool,
}

impl TextDevice {
    /// Adds text, as much of it as the limit lets in.
    fn push(&mut self, piece: &str) {
        if self.full {
            return;
        }
        let piece = without_controls(piece);
        let piece = piece.as_str();
        let room = most().saturating_sub(self.text.len());
        if piece.len() <= room {
            self.text.push_str(piece);
            return;
        }
        let mut cut = room;
        while !piece.is_char_boundary(cut) {
            cut -= 1;
        }
        self.text.push_str(&piece[..cut]);
        self.full = true;
    }

    /// Ends a run or a page: the next text is another word.
    fn end_line(&mut self) {
        if !self.text.is_empty() && !self.text.ends_with(char::is_whitespace) {
            self.push("\n");
        }
    }
}

impl<'a> Device<'a> for TextDevice {
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode) {}

    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, _: DrawProps<'a>, _: &DrawMode) {
        for glyph in run.glyphs() {
            match glyph.as_unicode() {
                Some(BfString::Char(character)) => {
                    let mut buffer = [0; 4];
                    self.push(character.encode_utf8(&mut buffer));
                }
                Some(BfString::String(text)) => self.push(&text),
                None => {}
            }
        }
        self.end_line();
    }

    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}
