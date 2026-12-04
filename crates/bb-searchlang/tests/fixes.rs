//! What a mistake of a search offers to put it right (*Use "…"*): the text that takes its place,
//! written as the language reads it back, and the message without the question (UX §4.3).

#![cfg(test)]

use bb_core as _;
use proptest as _;
use serde as _;
use serde_json as _;

use bb_searchlang::messages;
use bb_searchlang::vectors::sample_fields;
use bb_searchlang::{Mistake, check, parse_with, print};

/// A text parsed and checked against the sample fields, printed.
fn checked(text: &str) -> Result<String, Vec<Mistake>> {
    let search = parse_with(text, &sample_fields()).map_err(|mistake| vec![mistake])?;
    check(search, &sample_fields()).map(|search| print(search.search()))
}

fn mistakes_of(text: &str) -> Vec<Mistake> {
    checked(text).expect_err(text)
}

#[test]
fn qry_01_a_mistake_carries_the_text_that_puts_it_right_as_the_language_reads_it() {
    // A field: the word that was meant, and the message that says the mistake without asking.
    let [field] = mistakes_of("prio is high").try_into().expect("one mistake");
    let fix = field
        .fix
        .expect("a field that is close to one is put right");
    assert_eq!(fix.insert, "priority");
    assert_eq!(fix.key, messages::UNKNOWN_FIELD);
    // A choice of two words, typed in quotes: the fix keeps its quotes, so it reads back as the choice.
    let text = "status is \"In progrezz\"";
    let [choice] = mistakes_of(text).try_into().expect("one mistake");
    let fix = choice
        .fix
        .expect("a choice that is close to one is put right");
    assert_eq!(fix.insert, "\"In progress\"");
    assert_eq!(fix.key, messages::UNKNOWN_CHOICE);
    let fixed = format!(
        "{}{}{}",
        &text[..choice.span.start],
        fix.insert,
        &text[choice.span.end..]
    );
    assert_eq!(checked(&fixed), Ok("status is \"In progress\"".to_owned()));
    // Nothing close: nothing to put right.
    let [far] = mistakes_of("zzzzzz is high")
        .try_into()
        .expect("one mistake");
    assert_eq!(far.fix, None);
}
