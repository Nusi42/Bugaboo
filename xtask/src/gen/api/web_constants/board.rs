//! The highest card limit of a board and the most cards of a cell in one answer, for the browser client.

use anyhow::{Context as _, bail};

use super::{TS_HEADER, number_const};
use crate::source::Source;

const SAVED_SEARCH_SOURCE: &str = "crates/bb-core/src/saved_search.rs";
const BOARD_SOURCE: &str = "crates/bb-app/src/boards/types.rs";

/// The number a source writes as a constant, found by its path.
fn number_in(sources: &[Source], path: &str, name: &str) -> anyhow::Result<String> {
    let Some((_, text)) = sources.iter().find(|(each, _)| each == path) else {
        bail!("{path} is missing");
    };
    let file = syn::parse_file(text).with_context(|| format!("{path} is not Rust"))?;
    number_const(&file, path, name)
}

/// The highest card limit of a column of a board and the most cards one cell gives in one answer, as
/// constants for the browser client: the box of a card limit, its words and the reads of *Show more*
/// say these numbers and do not write them a second time.
pub(crate) fn board(sources: &[Source]) -> anyhow::Result<String> {
    let most = number_in(sources, SAVED_SEARCH_SOURCE, "CARD_LIMIT_MAX")?;
    let cards = number_in(sources, BOARD_SOURCE, "CARDS_MAX")?;
    Ok(format!(
        "{TS_HEADER}/** The highest card limit of a column of a board (`CARD_LIMIT_MAX` of the server). */
export const cardLimitMax = {most};

/** The most cards one cell of a board gives in one answer (`CARDS_MAX` of the server). */
export const cardsMax = {cards};
"
    ))
}
