//! The checks of the words a text search looks up, in one place: the words of a `contains` of the
//! search language and the words of *Search documents* (DOC-05) are judged here and answer the same
//! mistakes. Each word is one more lookup in the text index, a start of too few letters would match
//! nearly every word, and a word the index never keeps would be found nowhere (ADR-0016, amendment
//! M5). The checks count the text as typed, lower-cased (`checked_words`), so the browser and the
//! server answer alike.

use bb_core::text_words::{SearchWord, checked_words};

use crate::limits::{MAX_CONTAINS_WORDS, MIN_PREFIX_CHARS};
use crate::messages as key;
use crate::mistake::Mistake;
use crate::span::Span;

/// The mistakes of the words of `text`, each at `span`: too many words, a word too long for the
/// index, or a start with too few letters. None when the words may be looked up.
#[must_use]
pub fn words_mistakes(text: &str, span: Span) -> Vec<Mistake> {
    let words = checked_words(text);
    let mut mistakes = Vec::new();
    if words.len() > MAX_CONTAINS_WORDS {
        mistakes.push(Mistake::new(
            span,
            key::TOO_MANY_WORDS,
            &[("limit", &MAX_CONTAINS_WORDS.to_string())],
        ));
    }
    if words.iter().any(SearchWord::is_too_long) {
        mistakes.push(Mistake::new(span, key::WORD_TOO_LONG, &[]));
    }
    if words
        .iter()
        .any(|word| word.is_prefix() && !word.matches_by_start())
    {
        mistakes.push(Mistake::new(
            span,
            key::PREFIX_TOO_SHORT,
            &[("limit", &MIN_PREFIX_CHARS.to_string())],
        ));
    }
    mistakes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(text: &str) -> Vec<String> {
        words_mistakes(text, Span::new(0, text.len()))
            .into_iter()
            .map(|mistake| mistake.key)
            .collect()
    }

    #[test]
    fn doc_05_the_words_of_a_search_are_judged_in_one_place() {
        assert!(keys("crash on sa*").is_empty());
        let many: Vec<String> = (0..=MAX_CONTAINS_WORDS).map(|n| format!("w{n}")).collect();
        assert_eq!(keys(&many.join(" ")), [key::TOO_MANY_WORDS]);
        assert_eq!(keys(&"a".repeat(300)), [key::WORD_TOO_LONG]);
        assert_eq!(keys("c*"), [key::PREFIX_TOO_SHORT]);
    }
}
