//! Previews (ATT-04, ADR-0032 §4): a small picture of an image or of the first page of a PDF.
//!
//! A preview is made by `bugaboo preview`, a child process of the server ([`spawn`]), because the
//! libraries that read pictures and PDFs are the most likely place for a crafted file to find a
//! bug. The child is started with nothing of the server's: an empty environment, the folder where
//! previews are made as its working folder, the bytes of the file on its standard input and one
//! small PNG, the one safe image type the page shows ([`bb_core::files::PREVIEW_MEDIA_TYPE`]), on
//! its standard output. It is held to limits that are named here and nowhere else:
//!
//! - **pixels** ([`MAX_IMAGE_PIXELS`]): a picture that says it has more is refused before a single
//!   pixel is decoded, so a small file that unpacks to gigabytes (a decompression bomb) costs
//!   nothing;
//! - **memory**: what the decoder of pictures may allocate ([`MAX_DECODER_BYTES`]), and what the
//!   child may use altogether ([`MAX_CHILD_MEMORY_BYTES`] on the heap, and on Linux
//!   [`MAX_CHILD_ADDRESS_SPACE_BYTES`] of address space, see [`limits`]), so a PDF whose picture
//!   unpacks to gigabytes ends the child and nothing else; the page of a PDF is drawn into a picture
//!   of at most [`PREVIEW_EDGE_PIXELS`] on its longest side;
//! - **time** ([`TIME_LIMIT`]): the server stops the child when it takes longer;
//! - **size** ([`MAX_INPUT_BYTES`]): a bigger input is not read.
//!
//! A file that is refused, broken, too slow or that crashes the child gets no preview, and the
//! server goes on.
//!
//! The same child, under the same limits, reads the text of a PDF or a plain-text file for search
//! ([`ChildWork::Text`], DOC-05): reading a PDF is parsing a hostile file too. Its answer is UTF-8
//! text of at most [`FILE_TEXT_MAX_BYTES`](bb_core::files::FILE_TEXT_MAX_BYTES), and a file that is
//! refused, broken, too slow or that crashes the child has no text.

mod limits;
mod pdf;
mod raster;
mod spawn;
mod text;

use std::io::{Read, Write};
use std::time::Duration;

use bb_core::files::{BIGGEST_FILE_BYTES, ChildWork, MEGABYTE, PreviewKind, TextKind};

pub use limits::{
    ChildAllocator, MAX_CHILD_ADDRESS_SPACE_BYTES, MAX_CHILD_MEMORY_BYTES, SHUT_IN_REPORT,
    child_allocator, lock_down, shut_in_in, shut_in_report,
};
// `create` is public in every build: the tests of the server run the child by hand to read how it
// ended, and a re-export only for them would leave it an unreachable `pub` in the program's build.
pub use spawn::{PreviewCommand, PreviewOutcome, ShutInSeen, create, read_text};

/// The longest side of a preview, in pixels. Big enough to see what a screenshot shows in the row
/// of the *Files* block and in the larger view, small enough to send at once.
pub const PREVIEW_EDGE_PIXELS: u32 = 640;

/// The most pixels a picture may have to get a preview (about 40 megapixels: what a good camera
/// takes). It is checked from the header of the picture, before anything is decoded.
pub const MAX_IMAGE_PIXELS: u64 = 40_000_000;

/// The most memory the decoder of pictures may ask for, in bytes.
pub const MAX_DECODER_BYTES: u64 = 512 * MEGABYTE;

/// How long the child may take before the server stops it.
pub const TIME_LIMIT: Duration = Duration::from_secs(20);

/// The biggest file the child reads: the biggest file the settings allow.
pub const MAX_INPUT_BYTES: u64 = BIGGEST_FILE_BYTES;

/// The biggest preview the server accepts from the child, in bytes. A preview that is bigger is
/// not a small safe picture and is thrown away.
pub const MAX_OUTPUT_BYTES: u64 = 4 * MEGABYTE;

/// Why a file got no preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewRefusal {
    /// The picture has more pixels than [`MAX_IMAGE_PIXELS`].
    TooManyPixels,
    /// The file is bigger than [`MAX_INPUT_BYTES`].
    TooLarge,
    /// The file is no picture or PDF the libraries can read, or it is broken.
    Unreadable,
}

impl PreviewRefusal {
    /// The exit code of the child for this refusal; `0` is a preview, `1` an error of the file
    /// system, and a crash has whatever code the system gives it.
    #[must_use]
    pub const fn exit_code(self) -> i32 {
        match self {
            Self::TooManyPixels => 3,
            Self::TooLarge => 4,
            Self::Unreadable => 5,
        }
    }
}

/// The preview of a picture or of the first page of a PDF, as PNG bytes.
///
/// # Errors
/// The reason the file gets no preview.
pub fn render(kind: PreviewKind, bytes: &[u8]) -> Result<Vec<u8>, PreviewRefusal> {
    guarded(bytes, |bytes| match kind {
        PreviewKind::Image => raster::render(bytes),
        PreviewKind::Pdf => pdf::render(bytes),
    })
}

/// The text of a PDF or a plain-text file, at most
/// [`FILE_TEXT_MAX_BYTES`](bb_core::files::FILE_TEXT_MAX_BYTES) of it.
///
/// # Errors
/// The reason the file has no text.
pub fn text_of(kind: TextKind, bytes: &[u8]) -> Result<String, PreviewRefusal> {
    guarded(bytes, |bytes| text::read(kind, bytes))
}

/// What the child makes of `bytes` for its work, as the bytes it writes.
///
/// # Errors
/// The reason the file gets nothing.
pub fn work_on(work: ChildWork, bytes: &[u8]) -> Result<Vec<u8>, PreviewRefusal> {
    match work {
        ChildWork::Preview(kind) => render(kind, bytes),
        ChildWork::Text(kind) => text_of(kind, bytes).map(String::into_bytes),
    }
}

/// Runs a reader of the libraries on `bytes` within the limit of the input: a file that is too big
/// is not read, and a library that panics on a crafted file ends in the same place as one that
/// refuses it.
fn guarded<T>(
    bytes: &[u8],
    reader: impl FnOnce(&[u8]) -> Result<T, PreviewRefusal> + std::panic::UnwindSafe,
) -> Result<T, PreviewRefusal> {
    if u64::try_from(bytes.len()).map_err(|_| PreviewRefusal::TooLarge)? > MAX_INPUT_BYTES {
        return Err(PreviewRefusal::TooLarge);
    }
    std::panic::catch_unwind(|| reader(bytes)).unwrap_or(Err(PreviewRefusal::Unreadable))
}

/// What `bugaboo preview` does: limits its own memory and shuts itself in (the child must not go on
/// without that), tells the server on its standard error how far the kernel shut it in, reads the
/// file from its standard input, writes the preview or the text to its standard output, and answers
/// the exit code of the process (see [`PreviewRefusal::exit_code`]).
#[must_use]
pub fn run(work: ChildWork, allocator: &ChildAllocator) -> i32 {
    let Ok(shut_in) = limits::apply(allocator) else {
        return 1;
    };
    if let Some(shut_in) = shut_in {
        // A report that cannot be written leaves the server without one, and it says nothing.
        let mut said = std::io::stderr().lock();
        said.write_all(shut_in_report(shut_in).as_bytes())
            .and_then(|()| said.flush())
            .ok();
    }
    run_streams(work, std::io::stdin().lock(), std::io::stdout().lock())
}

/// Reads the file from `input`, writes the preview or the text to `output`, and answers the exit
/// code.
#[must_use]
pub fn run_streams(work: ChildWork, input: impl Read, mut output: impl Write) -> i32 {
    let mut bytes = Vec::new();
    // One byte more than the limit is read, so a bigger file is seen as bigger.
    if input
        .take(MAX_INPUT_BYTES + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return 1;
    }
    match work_on(work, &bytes) {
        Ok(made) => i32::from(
            output
                .write_all(&made)
                .and_then(|()| output.flush())
                .is_err(),
        ),
        Err(refusal) => refusal.exit_code(),
    }
}

/// The preview as PNG, written the one way for pictures and for pages.
fn encode(image: &image::DynamicImage) -> Result<Vec<u8>, PreviewRefusal> {
    let mut png = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|_| PreviewRefusal::Unreadable)?;
    Ok(png.into_inner())
}

#[cfg(test)]
mod tests;
