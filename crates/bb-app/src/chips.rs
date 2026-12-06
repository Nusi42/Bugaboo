//! The chips of a text (ADR-0011, ADR-0051, decision 8): which issue IDs of a text are chips for
//! one reader, and the line (status and title) of each. The one rule of chips, for comments,
//! descriptions and long texts of issues and for pages of the documents.
//!
//! An issue ID is a chip only when the reader sees the issue (`line_of`, the rule of every list of
//! issues); any other stays text, as one that names nothing. Only the first `MAX_RESOLVED_ISSUE_IDS`
//! issue IDs of a text are looked up, the rest stay text without a look-up, and the ones looked up
//! are found together, in a fixed number of statements (`issues_with_keys`), so a hostile text
//! cannot make a page cost a statement for each ID or a query too deep for the database.

use std::collections::HashMap;

use bb_core::readable_id::ReadableId;
use bb_markdown::{MAX_RESOLVED_ISSUE_IDS, Token, TokenKind};

use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx, internal, locked};
use crate::relations::IssueLine;

/// What the issue IDs of a text come to for one reader.
#[derive(Debug, Default)]
pub(crate) struct Chips {
    /// The places among the tokens of the issue IDs that stay plain text.
    pub(crate) plain: Vec<usize>,
    /// The line of each issue that is a chip, once, in the order the text first names it.
    pub(crate) lines: Vec<IssueLine>,
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The chips of the issue IDs among `tokens` of `text` for `actor`. A reader's answer for a
    /// written ID is kept for the request, so many texts of one page look each ID up once.
    pub(crate) async fn issue_chips(
        &self,
        actor: &Actor,
        text: &str,
        tokens: &[Token],
    ) -> Result<Chips, AppError> {
        let mut chips = Chips::default();
        let written_of = |token: &Token| &text[token.start..token.end];
        let mut asked: Vec<(usize, &str)> = Vec::new();
        for (index, token) in tokens
            .iter()
            .enumerate()
            .filter(|(_, token)| token.kind == TokenKind::IssueId)
        {
            if asked.len() < MAX_RESOLVED_ISSUE_IDS {
                asked.push((index, written_of(token)));
            } else {
                chips.plain.push(index);
            }
        }
        self.look_up_chips(actor, &asked).await?;
        let known = locked(&self.known.issue_ids);
        for (index, written) in asked {
            match known
                .get(&(actor.person.id, written.to_owned()))
                .cloned()
                .flatten()
            {
                Some(line) => {
                    if !chips.lines.iter().any(|known| known.id == line.id) {
                        chips.lines.push(line);
                    }
                }
                None => chips.plain.push(index),
            }
        }
        chips.plain.sort_unstable();
        Ok(chips)
    }

    /// Looks up the written IDs the request has no answer for yet, all together, and keeps the
    /// line of each the reader sees (none for the others).
    async fn look_up_chips(&self, actor: &Actor, asked: &[(usize, &str)]) -> Result<(), AppError> {
        let mut wanted: Vec<(String, ReadableId)> = Vec::new();
        {
            let mut known = locked(&self.known.issue_ids);
            for (_, written) in asked {
                let place = (actor.person.id, (*written).to_owned());
                if known.contains_key(&place)
                    || wanted.iter().any(|(already, _)| already == written)
                {
                    continue;
                }
                match written.parse::<ReadableId>() {
                    Ok(key) => wanted.push(((*written).to_owned(), key)),
                    // Not an issue ID at all: it names nothing.
                    Err(_) => {
                        known.insert(place, None);
                    }
                }
            }
        }
        if wanted.is_empty() {
            return Ok(());
        }
        let found = self
            .store()
            .issues_with_keys(wanted.iter().map(|(_, key)| key.clone()).collect())
            .await
            .map_err(|error| internal::<S>(&error))?;
        let by_key: HashMap<ReadableId, bb_core::issue::Issue> = found.into_iter().collect();
        let mut maker = self.line_maker().await?;
        for (written, key) in wanted {
            let line = match by_key.get(&key) {
                Some(issue) => self.line_of(actor, &mut maker, issue).await?,
                None => None,
            };
            locked(&self.known.issue_ids).insert((actor.person.id, written), line);
        }
        Ok(())
    }
}
