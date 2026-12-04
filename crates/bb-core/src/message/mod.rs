//! Messages: every text a person reads comes from `messages/en.json` by key (UX-07).
//!
//! `cargo xtask gen messages` writes the folder `generated` from the catalog (and the texts, sorted by
//! key, into `catalog.generated.rs`): one constant per message without placeholders and one function
//! per message with placeholders, with one placeholder as a typed argument and several as the
//! named fields of a struct, so no two values can change places unseen. Code never writes a
//! message key as text, so a key that does not exist does not compile (TXT-CATALOG finds keys that
//! nothing uses). The same holds for the message that a word makes (`words!` with `messages`,
//! [`derived_key!`](crate::derived_key)): the key is looked up in the catalog when the program is
//! built, and one that is not there stops the build.

use jiff::Timestamp;

#[path = "catalog.generated.rs"]
mod catalog;
mod generated;
mod render;

use catalog::CATALOG;
pub use generated::*;

/// The words of Rust that a placeholder cannot be called as it is.
const RUST_KEYWORDS: [&str; 9] = [
    "type", "match", "ref", "self", "fn", "loop", "in", "mod", "use",
];

/// The name a placeholder has in Rust, as a parameter or a field of the generated code: `due-date`
/// is `due_date`, and a keyword of Rust gets a trailing underscore. The one rule: `cargo xtask gen
/// messages` writes the code by it, and [`crate::wording::Said`] finds a placeholder by it.
#[must_use]
pub fn rust_name(placeholder: &str) -> String {
    let plain: String = placeholder
        .chars()
        .map(|c| if c == '-' { '_' } else { c })
        .collect();
    if RUST_KEYWORDS.contains(&plain.as_str()) {
        format!("{plain}_")
    } else {
        plain
    }
}

/// The key of one message in the catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MessageKey(&'static str);

impl MessageKey {
    /// Only the generated code makes keys, from the catalog.
    pub(crate) const fn new(key: &'static str) -> Self {
        Self(key)
    }

    /// The key that [`derived_key!`](crate::derived_key) made from a word. It has to be in the
    /// catalog: in a `const` (which the macro makes) a key that is not there stops the build.
    #[doc(hidden)]
    #[must_use]
    pub const fn __derived(key: &'static str) -> Self {
        assert!(
            in_catalog(key),
            "a message made from a word is not in messages/en.json; add it and run `cargo xtask gen messages`"
        );
        Self(key)
    }

    /// The key as written in the catalog, for example `error.resource.not-found`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }

    /// The English template of this message, with its placeholders still in it.
    #[must_use]
    pub fn template(self) -> &'static str {
        CATALOG
            .binary_search_by(|(key, _)| (*key).cmp(self.0))
            .map_or(self.0, |found| CATALOG[found].1)
    }
}

impl serde::Serialize for MessageKey {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.0)
    }
}

impl std::fmt::Display for MessageKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.0)
    }
}

/// Whether `key` is a key of the catalog (which is sorted by key, so the search halves the list).
const fn in_catalog(key: &str) -> bool {
    let (mut low, mut high) = (0, CATALOG.len());
    while low < high {
        let middle = low + (high - low) / 2;
        match compare(CATALOG[middle].0.as_bytes(), key.as_bytes()) {
            Order::Less => low = middle + 1,
            Order::Greater => high = middle,
            Order::Equal => return true,
        }
    }
    false
}

/// How two texts are ordered, byte by byte, as `str` orders them (`Ord` is not `const` yet).
enum Order {
    Less,
    Equal,
    Greater,
}

const fn compare(a: &[u8], b: &[u8]) -> Order {
    let mut at = 0;
    while at < a.len() && at < b.len() {
        if a[at] != b[at] {
            return if a[at] < b[at] {
                Order::Less
            } else {
                Order::Greater
            };
        }
        at += 1;
    }
    if a.len() == b.len() {
        Order::Equal
    } else if a.len() < b.len() {
        Order::Less
    } else {
        Order::Greater
    }
}

/// The bytes of a key made from a prefix and a word: the prefix, then the word with each `_`
/// written as `-` (the way the catalog spells a word that has underscores).
#[doc(hidden)]
#[must_use]
pub const fn derive_key<const LENGTH: usize>(prefix: &str, word: &str) -> [u8; LENGTH] {
    let (prefix, word) = (prefix.as_bytes(), word.as_bytes());
    let mut key = [0_u8; LENGTH];
    let mut at = 0;
    while at < prefix.len() {
        key[at] = prefix[at];
        at += 1;
    }
    let mut from = 0;
    while from < word.len() {
        key[at + from] = if word[from] == b'_' { b'-' } else { word[from] };
        from += 1;
    }
    key
}

/// The text of the bytes that [`derive_key`] made. They are letters, digits and punctuation, so
/// they are always text.
#[doc(hidden)]
#[must_use]
pub const fn key_text(bytes: &'static [u8]) -> &'static str {
    match core::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(_) => "",
    }
}

/// The key of the message that belongs to a word: `derived_key!("error.", "auth.wrong-credentials")`
/// is `error.auth.wrong-credentials`. It is made when the program is built, from the word that is
/// written once next to the variant, so no table pairs a word with a key by hand. The key has to be
/// in the catalog: when it is not, the program does not compile (`tests/message_keys.rs`).
#[macro_export]
macro_rules! derived_key {
    ($prefix:literal, $word:literal) => {{
        const LENGTH: usize = $prefix.len() + $word.len();
        const BYTES: [u8; LENGTH] = $crate::message::derive_key::<LENGTH>($prefix, $word);
        const TEXT: &str = $crate::message::key_text(&BYTES);
        // A constant, so the catalog is asked when the program is built.
        const KEY: $crate::message::MessageKey = $crate::message::MessageKey::__derived(TEXT);
        KEY
    }};
}

/// A value for a placeholder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    /// Text, or anything shown as text.
    Text(String),
    /// A whole number, for `number` and `plural` placeholders.
    Number(i64),
    /// A moment, for `date` and `time` placeholders.
    Date(Timestamp),
}

impl Value {
    fn to_text(&self) -> String {
        match self {
            Self::Text(text) => text.clone(),
            Self::Number(number) => number.to_string(),
            Self::Date(moment) => moment.to_string(),
        }
    }

    fn as_number(&self) -> Option<i64> {
        match self {
            Self::Number(number) => Some(*number),
            Self::Text(_) | Self::Date(_) => None,
        }
    }
}

/// The English text of a message whose key and words came as text, as the mistakes of a search
/// carry them (a key of the catalog and the words of its placeholders); `None` for a key that is
/// not in the catalog.
#[must_use]
pub fn render_named(key: &str, words: &[(&str, &str)]) -> Option<String> {
    let found = CATALOG
        .binary_search_by(|(each, _)| (*each).cmp(key))
        .ok()?;
    let arguments: Vec<(&str, Value)> = words
        .iter()
        .map(|(name, word)| (*name, Value::Text((*word).to_owned())))
        .collect();
    Some(render::render(CATALOG[found].1, &arguments))
}

/// A message with the values for its placeholders, ready to be shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    key: MessageKey,
    arguments: Vec<(&'static str, Value)>,
}

impl Message {
    /// Only the generated functions make messages with arguments, so the arguments always match.
    pub(crate) fn with_arguments(key: MessageKey, arguments: Vec<(&'static str, Value)>) -> Self {
        Self { key, arguments }
    }

    /// The key, for clients that format the message themselves.
    #[must_use]
    pub const fn key(&self) -> MessageKey {
        self.key
    }

    /// The values of the placeholders, by name.
    #[must_use]
    pub fn arguments(&self) -> &[(&'static str, Value)] {
        &self.arguments
    }

    /// The English text with the values filled in.
    #[must_use]
    pub fn render(&self) -> String {
        render::render(self.key.template(), &self.arguments)
    }
}

impl From<MessageKey> for Message {
    fn from(key: MessageKey) -> Self {
        Self {
            key,
            arguments: Vec::new(),
        }
    }
}

impl std::fmt::Display for Message {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.render())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ux_07_a_message_without_placeholders_renders_its_catalog_text() {
        assert_eq!(Message::from(APP_NAME).render(), "Bugaboo");
        assert_eq!(APP_NAME.as_str(), "app.name");
        assert_eq!(APP_NAME.to_string(), "app.name");
    }

    #[test]
    fn ux_07_a_message_with_placeholders_takes_typed_arguments() {
        let message = shell_signed_in_as("Ana");
        assert_eq!(message.key().as_str(), "shell.signed-in-as");
        assert_eq!(message.arguments().len(), 1);
        assert_eq!(message.to_string(), "Signed in as Ana");
    }

    #[test]
    fn a_derived_key_is_the_prefix_and_the_word_with_hyphens() {
        let key = crate::derived_key!("error.", "auth.wrong-credentials");
        assert_eq!(key, ERROR_AUTH_WRONG_CREDENTIALS);
        assert_eq!(key.as_str(), "error.auth.wrong-credentials");
        assert_eq!(
            crate::derived_key!("permission.", "see-projects"),
            PERMISSION_SEE_PROJECTS
        );
    }

    #[test]
    fn the_catalog_is_sorted_so_lookups_find_every_key() {
        assert!(CATALOG.windows(2).all(|pair| pair[0].0 < pair[1].0));
        for (key, text) in CATALOG {
            assert!(!text.is_empty(), "{key}");
        }
    }
}
