//! *Search documents* (DOC-05, ADR-0016, amendment 2026-12-04, ADR-0051, decision 13): what a
//! search asks of the store, what the store finds, and the short piece of text a hit shows. The
//! words are the words of the index (`text_words`), the sight is the one rule of documents, and the
//! order is fixed: names that hold the words first, then the newest change, then the ID.

use std::fmt;
use std::str::FromStr;

use jiff::Timestamp;

use crate::document::{DocumentAddress, EntryKind};
use crate::id::{EntityId, FolderId, ProjectId, UserId};
use crate::security_log::Digest;
use crate::text_index::TextSource;
use crate::text_words::SearchWord;

/// How many words the piece of text of a hit shows at most.
pub const PIECE_WORDS: usize = 16;

/// How many of them stand before the first word of the search.
pub const PIECE_WORDS_BEFORE: usize = 5;

/// How many characters of a text the store reads before the first word of the search, for the
/// piece: enough for [`PIECE_WORDS_BEFORE`] words of the longest the index keeps rarely, of usual
/// words always. The store never reads a whole text, which can be 1 MiB, for a piece.
pub const PIECE_WINDOW_BEFORE_CHARS: u32 = 160;

/// How many characters of a text the store reads for the piece in all.
pub const PIECE_WINDOW_CHARS: u32 = 480;

/// What a reader sees of the documents, for a statement of the store: the one rule of sight of
/// documents (ADR-0051, decision 7) as data. A folder or a document is seen when it is in one of
/// `projects` (where the reader holds *See documents*) and not in the trash. The reader is named,
/// so the condition can narrow by the groups of a restricted folder or document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentSight {
    /// The projects whose documents the reader sees.
    pub projects: Vec<ProjectId>,
    /// The reader.
    pub person: UserId,
}

words! {
    /// Where a hit of *Search documents* was found: where the first word of the search stands,
    /// the name first.
    pub enum FoundIn {
        /// In the name of the folder or document.
        Name => "name",
        /// In the newest version of the page.
        Page => "page",
        /// In the text inside the newest version of the file.
        File => "file",
    }
}

words_in_api!(
    FoundIn,
    "Where a hit of Search documents was found: in the name, in the page or in the file."
);

impl FoundIn {
    /// Where the text of a row of the index stands; none for a source of an issue.
    #[must_use]
    pub const fn of_source(source: TextSource) -> Option<Self> {
        match source {
            TextSource::Name => Some(Self::Name),
            TextSource::Page => Some(Self::Page),
            TextSource::FileText => Some(Self::File),
            TextSource::Title
            | TextSource::Description
            | TextSource::Comment
            | TextSource::File
            | TextSource::Field => None,
        }
    }
}

/// Where a page of hits ends: the keys of its last hit, in the order of the search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HitCursor {
    /// Whether the name of the last hit holds the words.
    pub in_name: bool,
    /// When it changed last.
    pub changed_at: Timestamp,
    /// Its ID.
    pub id: EntityId,
}

impl HitCursor {
    /// The cursor of a hit.
    #[must_use]
    pub const fn of(entry: &FoundEntry) -> Self {
        Self {
            in_name: entry.in_name,
            changed_at: entry.changed_at,
            id: entry.id,
        }
    }

    /// The keys of the order, the greatest first: what the hits are sorted by.
    #[must_use]
    pub fn key(&self) -> (bool, Timestamp, EntityId) {
        (self.in_name, self.changed_at, self.id)
    }
}

impl fmt::Display for HitCursor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}.{}.{}",
            u8::from(self.in_name),
            self.changed_at.as_microsecond(),
            self.id
        )
    }
}

/// The text is not a cursor of *Search documents*.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidCursor;

impl FromStr for HitCursor {
    type Err = InvalidCursor;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut parts = text.splitn(3, '.');
        let in_name = match parts.next() {
            Some("1") => true,
            Some("0") => false,
            _ => return Err(InvalidCursor),
        };
        let changed_at = parts
            .next()
            .and_then(|micros| micros.parse::<i64>().ok())
            .and_then(|micros| Timestamp::from_microsecond(micros).ok())
            .ok_or(InvalidCursor)?;
        let id = parts
            .next()
            .and_then(|id| id.parse::<EntityId>().ok())
            .ok_or(InvalidCursor)?;
        Ok(Self {
            in_name,
            changed_at,
            id,
        })
    }
}

/// What *Search documents* asks the store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentSearch {
    /// The words as typed; the store prepares them (`text_words::search_words`), and every one
    /// must be in the folder or the document. No words find nothing.
    pub text: String,
    /// What the reader sees.
    pub sight: DocumentSight,
    /// Only names: Quick search.
    pub only_names: bool,
    /// The hits after this one, for the next page.
    pub after: Option<HitCursor>,
    /// How many hits of each kind (folders, documents) the store gives at most.
    pub limit: u64,
    /// When the search began: its statements, the pieces of its hits included, share the time of
    /// one search (SEC-17).
    pub began: std::time::Instant,
}

/// A folder or a document that has every word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundEntry {
    /// What it is.
    pub kind: EntryKind,
    /// Its ID.
    pub id: EntityId,
    /// Its address.
    pub address: DocumentAddress,
    /// What it is called.
    pub name: String,
    /// Its project.
    pub project: ProjectId,
    /// The folder it sits in; none at the top.
    pub parent: Option<FolderId>,
    /// When it changed last.
    pub changed_at: Timestamp,
    /// Whether its name holds every word.
    pub in_name: bool,
    /// The stored content of the newest version of a file, whose text inside is found for it.
    pub content: Option<Digest>,
}

/// Whose text a row of the index is: a folder or a document, or a stored content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextOwnerId {
    /// A folder or a document.
    Entry(EntityId),
    /// The content of a file.
    Content(Digest),
}

/// The part of a text of a hit around the first word, as the store read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundText {
    /// Whose text it is.
    pub owner: TextOwnerId,
    /// Where it stands.
    pub source: TextSource,
    /// The prepared words of the part that was read.
    pub words: String,
    /// Whether the part starts inside the text, so its first word may be cut.
    pub cut_before: bool,
    /// Whether the part ends inside the text, so its last word may be cut.
    pub cut_after: bool,
}

/// Where a hit was found and the piece of text it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HitPiece {
    /// The folder or document.
    pub id: EntityId,
    /// Where the first word was found.
    pub found_in: FoundIn,
    /// The words around it.
    pub piece: String,
}

/// Where a hit was found and the piece of text it shows: the name when it holds every word, else the
/// first of the page and the file whose text holds the first word, else the name. The piece is cut
/// from the stored words of that text around the first word of the search.
#[must_use]
pub fn found_in(entry: &FoundEntry, texts: &[FoundText], first: Option<&SearchWord>) -> HitPiece {
    let owns = |owner: TextOwnerId| match owner {
        TextOwnerId::Entry(id) => id == entry.id,
        TextOwnerId::Content(hash) => entry.content == Some(hash),
    };
    let of = |source: TextSource| {
        texts
            .iter()
            .find(|text| owns(text.owner) && text.source == source)
    };
    let order = if entry.in_name {
        [TextSource::Name, TextSource::Page, TextSource::FileText]
    } else {
        [TextSource::Page, TextSource::FileText, TextSource::Name]
    };
    let text = order.into_iter().find_map(of);
    let at = text.map_or(FoundIn::Name, |text| {
        FoundIn::of_source(text.source).unwrap_or(FoundIn::Name)
    });
    let piece = text.map_or_else(String::new, |text| piece(text, first));
    HitPiece {
        id: entry.id,
        found_in: at,
        piece,
    }
}

/// At most [`PIECE_WORDS`] of the words of a part of a text, from [`PIECE_WORDS_BEFORE`] before
/// the first that `first` matches (by its start, when it is looked up so), or from the start. A
/// word that the edge of the part may have cut is left out.
#[must_use]
pub fn piece(text: &FoundText, first: Option<&SearchWord>) -> String {
    let mut all: Vec<&str> = text
        .words
        .split(' ')
        .filter(|word| !word.is_empty())
        .collect();
    if text.cut_after {
        all.pop();
    }
    if text.cut_before && !all.is_empty() {
        all.remove(0);
    }
    let at = first
        .and_then(|first| {
            all.iter().position(|word| {
                if first.matches_by_start() {
                    word.starts_with(first.text())
                } else {
                    *word == first.text()
                }
            })
        })
        .unwrap_or(0);
    let start = at.saturating_sub(PIECE_WORDS_BEFORE);
    all.iter()
        .skip(start)
        .take(PIECE_WORDS)
        .copied()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::{DocumentId, SequentialIds};
    use crate::text_words::search_words;

    fn entry(in_name: bool) -> FoundEntry {
        let mut ids = SequentialIds::default();
        FoundEntry {
            kind: EntryKind::Page,
            id: DocumentId::generate(&mut ids).unwrap().into(),
            address: DocumentAddress::from_random([7; 16]),
            name: "Runbook".to_owned(),
            project: ProjectId::generate(&mut ids).unwrap(),
            parent: None,
            changed_at: Timestamp::UNIX_EPOCH,
            in_name,
            content: None,
        }
    }

    fn whole(words: &str) -> FoundText {
        FoundText {
            owner: TextOwnerId::Entry(entry(false).id),
            source: TextSource::Page,
            words: words.to_owned(),
            cut_before: false,
            cut_after: false,
        }
    }

    #[test]
    fn doc_05_the_piece_stands_around_the_first_word() {
        let words = (1..=40)
            .map(|n| format!("w{n}"))
            .collect::<Vec<_>>()
            .join(" ");
        let first = search_words("w20");
        assert_eq!(
            piece(&whole(&words), first.first()),
            "w15 w16 w17 w18 w19 w20 w21 w22 w23 w24 w25 w26 w27 w28 w29 w30"
        );
        let start = search_words("w2*");
        assert!(piece(&whole(&words), start.first()).starts_with("w1 w2 "));
        assert!(piece(&whole(&words), None).starts_with("w1 w2 "));
        // The words the edges of a part may have cut are left out.
        let part = FoundText {
            cut_before: true,
            cut_after: true,
            ..whole("rt of the first word and its ta")
        };
        assert_eq!(piece(&part, None), "of the first word and its");
    }

    #[test]
    fn doc_05_a_hit_says_where_it_was_found() {
        let first = search_words("zephyr");
        let content = Digest::from_slice(&[9; 32]).unwrap();
        let hit = FoundEntry {
            content: Some(content),
            ..entry(false)
        };
        let text = |owner, source, words: &str| FoundText {
            owner,
            source,
            words: words.to_owned(),
            cut_before: false,
            cut_after: false,
        };
        let texts = [
            text(
                TextOwnerId::Content(content),
                TextSource::FileText,
                "made for zephyr",
            ),
            text(TextOwnerId::Entry(hit.id), TextSource::Name, "zephyr notes"),
        ];
        let found = found_in(&hit, &texts, first.first());
        assert_eq!(
            (found.found_in, found.piece.as_str()),
            (FoundIn::File, "made for zephyr")
        );
        let named = FoundEntry {
            in_name: true,
            ..hit.clone()
        };
        assert_eq!(
            found_in(&named, &texts, first.first()).found_in,
            FoundIn::Name
        );
        // The text of another content is not this hit's.
        let other = FoundEntry {
            content: None,
            ..hit
        };
        assert_eq!(
            found_in(&other, &texts, first.first()).found_in,
            FoundIn::Name
        );
    }

    #[test]
    fn doc_05_a_cursor_is_read_back_and_nothing_else_is() {
        let cursor = HitCursor::of(&entry(true));
        assert_eq!(cursor.to_string().parse::<HitCursor>(), Ok(cursor));
        for bad in ["", "2.0.x", "1.x", "1.0.not-an-id"] {
            assert_eq!(bad.parse::<HitCursor>(), Err(InvalidCursor), "{bad}");
        }
    }
}
