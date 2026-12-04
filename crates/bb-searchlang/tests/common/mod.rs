//! What the tests of the language share: a text read and checked against the sample fields.

use bb_searchlang::vectors::sample_fields;
use bb_searchlang::{Mistake, check, parse_with, print};

/// A text parsed and checked against the sample fields, printed.
pub(crate) fn checked(text: &str) -> Result<String, Vec<Mistake>> {
    let search = parse_with(text, &sample_fields()).map_err(|mistake| vec![mistake])?;
    check(search, &sample_fields()).map(|search| print(search.search()))
}

/// The mistakes of a text that the tests expect to be refused.
pub(crate) fn mistakes_of(text: &str) -> Vec<Mistake> {
    checked(text).expect_err(text)
}
