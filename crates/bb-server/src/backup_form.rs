//! The file of the data folder that says whether backups are encrypted (SEC-20, ADR-0046,
//! amendment "backups are encrypted"). The setting `backups.encrypted` is the answer; this file
//! repeats it for the two backups that are made while the settings cannot be read: the one before
//! an upgrade and the one before a restore. It is written when the setting changes, at every start
//! and with every backup of the server.

use bb_app::backups::backup_form_of;
use bb_core::backup::form::BackupForm;
use bb_store::{AuthStorage, Database, StoreError};

use crate::data_folder::{DataFolder, Existing, write_private};

/// What the file says; `None` when there is none. A file that cannot be read says *encrypted*, so
/// nobody gets an open backup because of it.
pub(crate) fn remembered(data: &DataFolder) -> Option<BackupForm> {
    match std::fs::read(data.backup_form_file()) {
        Ok(text) => Some(BackupForm::read(&String::from_utf8_lossy(&text))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => Some(BackupForm::Encrypted),
    }
}

/// Writes `form` into the file, unless it says so already.
pub(crate) fn remember(data: &DataFolder, form: BackupForm) -> std::io::Result<()> {
    if remembered(data) == Some(form) {
        return Ok(());
    }
    write_private(
        &data.backup_form_file(),
        format!("{}\n", form.word()).as_bytes(),
        Existing::Replace,
    )
}

/// Writes down what the settings say now. A failure is only logged: the file still says what it
/// said, and the next backup and the next start write it again.
pub(crate) fn follow_the_settings(data: &DataFolder, form: BackupForm) {
    if let Err(error) = remember(data, form) {
        tracing::warn!(cause = %error, "the form of the backups was not written down");
    }
}

/// The form of a backup of `database` made without its settings (before an upgrade, before a
/// restore): the stricter of what the file says and what the stored setting says, read without the
/// keys. Another server with a data folder of its own may have switched the encryption on in a
/// shared database since this file was written. A database whose people were never asked, which
/// an older Bugaboo used, has no setting: then the file counts, and without a file the backup is
/// made as it always was. A database that does not answer (a damaged one, or a new one without
/// tables, which a restore may both replace) counts as *encrypted*.
pub(crate) async fn without_settings(data: &DataFolder, database: &Database) -> BackupForm {
    let file = remembered(data);
    match database.stored_backup_form().await {
        Ok(Some(stored)) => file.map_or(stored, |file| file.stricter(stored)),
        Ok(None) => file.unwrap_or(BackupForm::Open),
        Err(_) => BackupForm::Encrypted,
    }
}

/// The form of a backup the command line makes now: the setting, or *not encrypted* for a
/// database that an older Bugaboo used and whose people were never asked.
pub(crate) async fn of_the_settings(storage: &AuthStorage) -> Result<BackupForm, StoreError> {
    if storage.database().asks_about_encryption().await? {
        backup_form_of(storage).await
    } else {
        Ok(BackupForm::Open)
    }
}
