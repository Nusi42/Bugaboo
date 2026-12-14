//! The rules of ten people on documents at once (architecture §11, "Ten people on documents",
//! TEST-CONCURRENT, DOC-02, DOC-03, DOC-07, DOC-08):
//!
//! - No text of a page is lost: every save and restore that was kept is a version of the page with
//!   its text and its person, the versions of the page run up one by one with an event each, the
//!   page holds the text of the last one, and a text whose save was refused (two people on one
//!   page, a restore or a move meanwhile, its folder deleted) is the draft of its person.
//! - A page whose folder went to the trash while somebody edited it is in the trash with it.
//! - Two people who lock one file at the same moment get one lock between them, and no file lock
//!   outlives its [`FILE_LOCK_DAYS`].
//! - Every version of a file the run uploaded, while it was locked or not, has its file in the
//!   store, and every upload that was kept is a version of its person.
//! - Nobody outside the groups of a folder restricted while people read sees anything inside it.
//!
//! A change that came second and was told of the newer version is judged with the views
//! ([`crate::views`]): that version is a save or a restore somebody kept.

use std::collections::BTreeSet;

use bb_core::document::{FILE_LOCK_DAYS, PAGE_PART};
use bb_core::edit::{DraftTarget, EditWhat};
use bb_core::event::{DomainEvent, EntityRef, RecordKind};
use bb_core::id::{DocumentId, EntityId, UserId};
use bb_core::technical::TechnicalName;
use bb_core::time::SECONDS_PER_DAY;
use bb_store::Database;

use crate::book::{Book, DraftEnd, PageTyped};
use crate::facts::{Facts, Failure, MOST_EVENTS, describe};
use crate::judge::Afterwards;

/// A version of a page or a file as the database holds it.
#[derive(Debug, Default)]
pub struct VersionFacts {
    /// The version of the document it made.
    pub version: i64,
    /// The ID of its person.
    pub author: String,
    /// The text of a page.
    pub text: Option<String>,
    /// For a file: whether its content is in the store.
    pub stored: bool,
}

/// A page or a file of the book as the database holds it.
#[derive(Debug, Default)]
pub struct DocumentFacts {
    /// Its ID.
    pub id: String,
    /// Its version.
    pub version: i64,
    /// Whether it is in the trash.
    pub in_trash: bool,
    /// Whether it went into the trash with a folder: that counted its version up under the event
    /// of the folder, not one of its own (ADR-0051).
    pub with_folder: bool,
    /// The version after each of its events that counted one, in the order they were committed.
    pub event_versions: Vec<i64>,
    /// Its versions, the oldest first.
    pub versions: Vec<VersionFacts>,
    /// Who holds the lock of a file, and since when (seconds since 1970).
    pub lock: Option<(String, i64)>,
}

/// The draft of a person for a page, if the database has one.
#[derive(Debug)]
pub struct PageDraft {
    /// The ID of the person.
    pub holder: String,
    /// The ID of the page.
    pub page: String,
    /// Its text.
    pub text: Option<String>,
}

/// What the database holds about the documents the book names.
#[derive(Debug, Default)]
pub struct DocumentsFacts {
    /// The pages and files of the book.
    pub documents: Vec<DocumentFacts>,
    /// The drafts of the people who typed into pages.
    pub drafts: Vec<PageDraft>,
}

/// What the edit lock and the draft of the text of a page name.
fn page_text(page: &str) -> Result<EditWhat, Failure> {
    Ok(EditWhat {
        record: EntityRef {
            kind: RecordKind::Document.into(),
            id: page.parse::<EntityId>().map_err(|e| describe(page, e))?,
        },
        part: TechnicalName::new(PAGE_PART).map_err(|e| describe(page, e))?,
    })
}

/// The last text each person typed into each page, in the order they typed them.
fn last_typed(book: &Book) -> Vec<&PageTyped> {
    let mut last: Vec<&PageTyped> = Vec::new();
    for typed in &book.pages_typed {
        match last
            .iter()
            .position(|each| each.holder == typed.holder && each.page == typed.page)
        {
            Some(at) => last[at] = typed,
            None => last.push(typed),
        }
    }
    last
}

/// The documents of the book whose versions are counted by kept saves, restores and uploads.
fn pages_and_files(book: &Book) -> BTreeSet<&str> {
    book.pages_kept
        .iter()
        .map(|kept| kept.page.as_str())
        .chain(book.uploaded.iter().map(|uploaded| uploaded.file.as_str()))
        .chain(book.trashed_while_edited.iter().map(String::as_str))
        .chain(book.file_locks.iter().map(|race| race.file.as_str()))
        .chain(book.pages_typed.iter().map(|typed| typed.page.as_str()))
        .collect()
}

/// Every kept save and restore is a version of its page with its text and person, the versions run
/// up one by one with an event each, and the page holds the text of the last one.
fn pages_lose_no_text(book: &Book, facts: &DocumentsFacts) -> Vec<String> {
    let mut found = Vec::new();
    for document in &facts.documents {
        let id = &document.id;
        let own = document.version - i64::from(document.with_folder);
        let counted: Vec<i64> = (2..=own).collect();
        if document.event_versions != counted {
            found.push(format!(
                "{id}: the events count the versions {:?}, the document is at {}",
                document.event_versions, document.version
            ));
        }
        let kept: Vec<_> = book
            .pages_kept
            .iter()
            .filter(|kept| &kept.page == id)
            .collect();
        for each in &kept {
            let version = document
                .versions
                .iter()
                .find(|version| version.version == each.version);
            match version {
                Some(version)
                    if version.text.as_deref() == Some(each.text.as_str())
                        && version.author == each.by => {}
                _ => found.push(format!(
                    "{id}: the save kept as version {} by {} is not a version with its text",
                    each.version, each.by
                )),
            }
        }
        let last = kept.iter().max_by_key(|kept| kept.version);
        let newest = document
            .versions
            .iter()
            .filter(|version| version.text.is_some())
            .max_by_key(|version| version.version);
        if let (Some(last), Some(newest)) = (last, newest)
            && newest.text.as_deref() != Some(last.text.as_str())
        {
            found.push(format!(
                "{id}: the page holds {:?}, the last save that was kept is {:?}",
                newest.text, last.text
            ));
        }
    }
    found
}

/// A text whose save was refused is the draft of its person at once, and the draft of a person who
/// went away is still there, unless a later save of theirs went through.
fn refused_texts_are_drafts(book: &Book, facts: &DocumentsFacts) -> Vec<String> {
    let mut found: Vec<String> = book
        .pages_typed
        .iter()
        .filter(|each| each.ending == DraftEnd::Refused && each.found_as_draft == Some(false))
        .map(|each| {
            format!(
                "{}: the text of a refused save is not the draft of {}: {}",
                each.page, each.holder, each.text
            )
        })
        .collect();
    for typed in last_typed(book) {
        if typed.ending == DraftEnd::Saved {
            continue;
        }
        let stored = facts
            .drafts
            .iter()
            .find(|each| each.holder == typed.holder && each.page == typed.page)
            .and_then(|each| each.text.as_deref());
        if stored != Some(typed.text.as_str()) {
            found.push(format!(
                "{}: the text of {} is lost: {}",
                typed.page, typed.holder, typed.text
            ));
        }
    }
    found
}

/// A page whose folder went to the trash while it was edited went with it.
fn trashed_pages_went_with_their_folder(book: &Book, facts: &DocumentsFacts) -> Vec<String> {
    book.trashed_while_edited
        .iter()
        .filter(|page| {
            !facts
                .documents
                .iter()
                .any(|document| &document.id == *page && document.in_trash)
        })
        .map(|page| format!("{page}: its folder was deleted, but it is not in the trash"))
        .collect()
}

/// One lock for people who locked one file at the same moment, and no lock past its days.
fn one_lock_a_file(book: &Book, facts: &DocumentsFacts, now: i64) -> Vec<String> {
    let mut found: Vec<String> = book
        .file_locks
        .iter()
        .filter(|race| race.locked.len() != 1)
        .map(|race| {
            format!(
                "{}: {} people locked it at once and {} got the lock",
                race.file,
                race.people.len(),
                race.locked.len()
            )
        })
        .collect();
    for document in &facts.documents {
        if let Some((holder, since)) = &document.lock
            && now - since > FILE_LOCK_DAYS * SECONDS_PER_DAY
        {
            found.push(format!(
                "{}: the lock of {holder} is older than {FILE_LOCK_DAYS} days",
                document.id
            ));
        }
    }
    found
}

/// Every version of a file has its content in the store, and every kept upload is a version of
/// its person.
fn every_version_has_its_file(book: &Book, facts: &DocumentsFacts) -> Vec<String> {
    let mut found = Vec::new();
    for uploaded in &book.uploaded {
        let Some(document) = facts.documents.iter().find(|each| each.id == uploaded.file) else {
            found.push(format!("{}: an uploaded file is gone", uploaded.file));
            continue;
        };
        if !document
            .versions
            .iter()
            .any(|version| version.version == uploaded.version && version.author == uploaded.by)
        {
            found.push(format!(
                "{}: the upload kept as version {} by {} is not a version",
                uploaded.file, uploaded.version, uploaded.by
            ));
        }
        for version in document.versions.iter().filter(|version| !version.stored) {
            found.push(format!(
                "{}: the file of version {} is not in the store",
                uploaded.file, version.version
            ));
        }
    }
    found
}

/// Nobody outside the groups of a restricted folder read anything inside it after the restriction,
/// and the people in its groups still read all of it.
fn a_restriction_leaks_nothing(book: &Book) -> Vec<String> {
    let restricted: BTreeSet<&str> = book.restricted.iter().map(String::as_str).collect();
    book.documents_read
        .iter()
        .flat_map(|read| {
            let saw: BTreeSet<&str> = read.saw.iter().map(String::as_str).collect();
            restricted.iter().filter_map(move |inside| {
                match (read.kept_out, saw.contains(inside)) {
                    (true, true) => Some(format!(
                        "{} saw {inside} after it was restricted",
                        read.person
                    )),
                    (false, false) => Some(format!(
                        "{} of its groups did not see {inside} after it was restricted",
                        read.person
                    )),
                    _ => None,
                }
            })
        })
        .collect()
}

/// What does not hold of the documents of a run, in words.
pub(crate) fn documents_hold_the_rules(
    book: &Book,
    facts: &Facts,
    afterwards: &Afterwards,
) -> Vec<String> {
    rules(book, &facts.documents, afterwards.now)
}

/// The rules of the documents on what the database holds of them; `now` is the end of the run in
/// seconds since 1970.
fn rules(book: &Book, facts: &DocumentsFacts, now: i64) -> Vec<String> {
    let mut found = pages_lose_no_text(book, facts);
    found.extend(refused_texts_are_drafts(book, facts));
    found.extend(trashed_pages_went_with_their_folder(book, facts));
    found.extend(one_lock_a_file(book, facts, now));
    found.extend(every_version_has_its_file(book, facts));
    found.extend(a_restriction_leaks_nothing(book));
    found
}

/// Reads what the rules of the documents look at: the pages and files the book names, with their
/// versions, events and locks, and the drafts of the people who typed into pages.
///
/// # Errors
/// Fails when the database cannot be read or the book names something that is not there.
pub(crate) async fn gather(database: &Database, book: &Book) -> Result<DocumentsFacts, Failure> {
    let mut facts = DocumentsFacts::default();
    let ids = pages_and_files(book);
    if ids.is_empty() {
        return Ok(facts);
    }
    let hashes = database.stored_file_hashes().await?;
    for id in ids {
        let document: DocumentId = id.parse().map_err(|e| describe(id, e))?;
        let stored = database
            .stored_document(document)
            .await?
            .ok_or_else(|| describe(id, "the document row is missing"))?;
        let record = EntityRef {
            kind: RecordKind::Document.into(),
            id: id.parse::<EntityId>().map_err(|e| describe(id, e))?,
        };
        let events = database.events_about(&record, MOST_EVENTS).await?;
        facts.documents.push(DocumentFacts {
            id: id.to_owned(),
            version: stored.document.version,
            in_trash: stored.document.deleted_at.is_some(),
            with_folder: stored.document.deleted_with.is_some(),
            event_versions: events
                .iter()
                .filter_map(DomainEvent::version_after)
                .collect(),
            versions: stored
                .versions
                .into_iter()
                .map(|version| VersionFacts {
                    version: version.record_version,
                    author: version.author.to_string(),
                    stored: version.file.is_none_or(|hash| hashes.contains(&hash)),
                    text: version.text,
                })
                .collect(),
            lock: stored
                .lock
                .map(|lock| (lock.holder.to_string(), lock.since.as_second())),
        });
    }
    for typed in last_typed(book) {
        let holder: UserId = typed
            .holder
            .parse()
            .map_err(|e| describe(&typed.holder, e))?;
        let draft = database
            .stored_draft(holder, DraftTarget::Editing(page_text(&typed.page)?))
            .await?;
        facts.drafts.push(PageDraft {
            holder: typed.holder.clone(),
            page: typed.page.clone(),
            text: draft.map(|draft| draft.text),
        });
    }
    Ok(facts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::{DocumentsRead, FileLockRace, FileUploaded, PageKept};

    const PAGE: &str = "page";
    const FILE: &str = "file";
    const ADA: &str = "ada";
    const BEN: &str = "ben";
    const NOW: i64 = 10 * SECONDS_PER_DAY;

    fn kept(version: i64, text: &str, by: &str) -> PageKept {
        PageKept {
            page: PAGE.to_owned(),
            version,
            text: text.to_owned(),
            by: by.to_owned(),
        }
    }

    fn version(number: i64, text: Option<&str>, by: &str) -> VersionFacts {
        VersionFacts {
            version: number,
            author: by.to_owned(),
            text: text.map(str::to_owned),
            stored: true,
        }
    }

    fn typed(holder: &str, text: &str, ending: DraftEnd, found: Option<bool>) -> PageTyped {
        PageTyped {
            page: PAGE.to_owned(),
            holder: holder.to_owned(),
            text: text.to_owned(),
            ending,
            found_as_draft: found,
        }
    }

    /// A page saved by Ada, then by Ben, whose first text was refused and found as his draft.
    fn a_page_two_people_wrote() -> (Book, DocumentsFacts) {
        let book = Book {
            pages_kept: vec![kept(2, "first", ADA), kept(3, "second", BEN)],
            pages_typed: vec![
                typed(ADA, "first", DraftEnd::Saved, None),
                typed(BEN, "too late", DraftEnd::Refused, Some(true)),
                typed(BEN, "second", DraftEnd::Saved, None),
            ],
            ..Book::default()
        };
        let facts = DocumentsFacts {
            documents: vec![DocumentFacts {
                id: PAGE.to_owned(),
                version: 3,
                in_trash: false,
                with_folder: false,
                event_versions: vec![2, 3],
                versions: vec![
                    version(1, Some(""), ADA),
                    version(2, Some("first"), ADA),
                    version(3, Some("second"), BEN),
                ],
                lock: None,
            }],
            drafts: Vec::new(),
        };
        (book, facts)
    }

    #[test]
    fn doc_07_ten_people_on_pages_lose_no_text() {
        let (book, facts) = a_page_two_people_wrote();
        assert_eq!(rules(&book, &facts, NOW), Vec::<String>::new());
        // A kept save that is no version and that the page does not hold; a skipped event and a
        // lost version, which leaves the page without the last save; a refused text that was not
        // the draft, and the last text of a person that is not there.
        let (mut book, mut facts) = a_page_two_people_wrote();
        book.pages_kept.push(kept(4, "third", ADA));
        assert_eq!(rules(&book, &facts, NOW).len(), 2);
        let (book, _) = a_page_two_people_wrote();
        facts.documents[0].event_versions = vec![3];
        facts.documents[0].versions.truncate(2);
        assert_eq!(rules(&book, &facts, NOW).len(), 3);
        let (mut book, facts) = a_page_two_people_wrote();
        book.pages_typed[1].found_as_draft = Some(false);
        book.pages_typed.truncate(2);
        assert_eq!(rules(&book, &facts, NOW).len(), 2);
    }

    #[test]
    fn doc_02_a_restore_while_somebody_edits_asks_compare_and_save() {
        // Ben's save after Ada's restore was told of the restore and refused; his text is his
        // draft, then his save on the newer version is kept.
        let (mut book, mut facts) = a_page_two_people_wrote();
        book.pages_kept.push(kept(4, "first", ADA));
        book.pages_typed.push(typed(
            BEN,
            "after the restore",
            DraftEnd::Refused,
            Some(true),
        ));
        facts.documents[0].version = 4;
        facts.documents[0].event_versions.push(4);
        facts.documents[0]
            .versions
            .push(version(4, Some("first"), ADA));
        facts.drafts.push(PageDraft {
            holder: BEN.to_owned(),
            page: PAGE.to_owned(),
            text: Some("after the restore".to_owned()),
        });
        assert_eq!(rules(&book, &facts, NOW), Vec::<String>::new());
        facts.drafts.clear();
        assert_eq!(rules(&book, &facts, NOW).len(), 1);
    }

    #[test]
    fn doc_07_two_people_locking_one_file_get_one_lock() {
        let race = |locked: &[&str]| FileLockRace {
            file: FILE.to_owned(),
            people: vec![ADA.to_owned(), BEN.to_owned()],
            locked: locked.iter().map(|each| (*each).to_owned()).collect(),
        };
        let file = |since: i64| DocumentFacts {
            id: FILE.to_owned(),
            version: 1,
            versions: vec![version(1, None, ADA)],
            lock: Some((ADA.to_owned(), since)),
            ..DocumentFacts::default()
        };
        let facts = DocumentsFacts {
            documents: vec![file(NOW - SECONDS_PER_DAY)],
            drafts: Vec::new(),
        };
        let book = Book {
            file_locks: vec![race(&[ADA])],
            uploaded: vec![FileUploaded {
                file: FILE.to_owned(),
                version: 1,
                by: ADA.to_owned(),
            }],
            ..Book::default()
        };
        assert_eq!(rules(&book, &facts, NOW), Vec::<String>::new());
        let both = Book {
            file_locks: vec![race(&[ADA, BEN])],
            ..Book::default()
        };
        assert_eq!(rules(&both, &facts, NOW).len(), 1);
        // A lock past its days, and a version whose file is not in the store.
        let mut old = DocumentsFacts {
            documents: vec![file(NOW - (FILE_LOCK_DAYS + 1) * SECONDS_PER_DAY)],
            drafts: Vec::new(),
        };
        old.documents[0].versions[0].stored = false;
        assert_eq!(rules(&book, &old, NOW).len(), 2);
    }

    #[test]
    fn doc_08_a_folder_deleted_while_a_page_in_it_is_edited_keeps_the_text_as_a_draft() {
        let book = Book {
            trashed_while_edited: vec![PAGE.to_owned()],
            pages_typed: vec![typed(
                BEN,
                "in a deleted folder",
                DraftEnd::Refused,
                Some(true),
            )],
            ..Book::default()
        };
        let mut facts = DocumentsFacts {
            documents: vec![DocumentFacts {
                id: PAGE.to_owned(),
                version: 2,
                in_trash: true,
                with_folder: true,
                versions: vec![version(1, Some(""), ADA)],
                ..DocumentFacts::default()
            }],
            drafts: vec![PageDraft {
                holder: BEN.to_owned(),
                page: PAGE.to_owned(),
                text: Some("in a deleted folder".to_owned()),
            }],
        };
        assert_eq!(rules(&book, &facts, NOW), Vec::<String>::new());
        facts.documents[0].in_trash = false;
        facts.documents[0].with_folder = false;
        facts.drafts.clear();
        // Out of the trash, its second version has no event of its own either.
        assert_eq!(rules(&book, &facts, NOW).len(), 3);
    }

    #[test]
    fn doc_03_a_restriction_set_under_load_leaks_nothing() {
        let read = |person: &str, kept_out: bool| DocumentsRead {
            person: person.to_owned(),
            kept_out,
            saw: vec!["open".to_owned(), "secret".to_owned()],
        };
        let book = Book {
            restricted: vec!["secret".to_owned()],
            documents_read: vec![read(ADA, false)],
            ..Book::default()
        };
        let facts = DocumentsFacts::default();
        assert_eq!(rules(&book, &facts, NOW), Vec::<String>::new());
        let leaked = Book {
            documents_read: vec![read(ADA, false), read(BEN, true)],
            restricted: book.restricted.clone(),
            ..Book::default()
        };
        assert_eq!(rules(&leaked, &facts, NOW).len(), 1);
        // A person of its groups who no longer reads inside it is found as well.
        let lost = Book {
            documents_read: vec![DocumentsRead {
                saw: vec!["open".to_owned()],
                ..read(ADA, false)
            }],
            ..book
        };
        assert_eq!(rules(&lost, &facts, NOW).len(), 1);
    }
}
