//! Whether a backup is encrypted (SEC-20), and the word the file in the data folder has for it:
//! the backup before an upgrade is made before the settings can be read, so the answer is also
//! written there (ADR-0046, amendment "backups are encrypted").

/// The form of a backup file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackupForm {
    /// Encrypted but for its open head ([`super::head`]).
    Encrypted,
    /// Readable by anybody who has the file: an installation that was not asked yet, or where a
    /// person switched the encryption off.
    Open,
}

/// The word for [`BackupForm::Encrypted`] in the file of the data folder.
const ENCRYPTED: &str = "encrypted";
/// The word for [`BackupForm::Open`].
const OPEN: &str = "not-encrypted";

impl BackupForm {
    /// The form that the setting `backups.encrypted` asks for.
    #[must_use]
    pub const fn of_setting(encrypted: bool) -> Self {
        if encrypted {
            Self::Encrypted
        } else {
            Self::Open
        }
    }

    /// The stricter of the two: *encrypted* when either is.
    #[must_use]
    pub const fn stricter(self, other: Self) -> Self {
        match (self, other) {
            (Self::Open, Self::Open) => Self::Open,
            _ => Self::Encrypted,
        }
    }

    /// What the file in the data folder holds for this form.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Encrypted => ENCRYPTED,
            Self::Open => OPEN,
        }
    }

    /// The form that the text of the file says. Only the whole word for a backup that is not
    /// encrypted means that: a file that is damaged or cut short means *encrypted*, so nobody
    /// gets an open backup by it.
    #[must_use]
    pub fn read(text: &str) -> Self {
        if text.trim() == OPEN {
            Self::Open
        } else {
            Self::Encrypted
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sec_20_the_stricter_form_is_encrypted_when_either_is() {
        use BackupForm::{Encrypted, Open};
        assert_eq!(Open.stricter(Open), Open);
        for (one, other) in [(Encrypted, Open), (Open, Encrypted), (Encrypted, Encrypted)] {
            assert_eq!(one.stricter(other), Encrypted);
        }
    }

    #[test]
    fn sec_20_only_the_whole_word_says_that_backups_are_not_encrypted() {
        for form in [BackupForm::Encrypted, BackupForm::Open] {
            assert_eq!(BackupForm::read(form.word()), form);
            assert_eq!(BackupForm::read(&format!("{}\n", form.word())), form);
        }
        for damaged in ["", "not-encr", "not encrypted", "open"] {
            assert_eq!(
                BackupForm::read(damaged),
                BackupForm::Encrypted,
                "{damaged}"
            );
        }
    }
}
