//! The setting *Virus check* (ATT-05, ADR-0052, decision 1): off at the start, or the address of the
//! ClamAV daemon that checks every new file before anybody gets it.

use super::{ChangedBy, Level, Setting, SettingDefinition, Text, settings};
use crate::message;

settings! {
    /// The virus check (ATT-05, ADR-0052): empty while it is off (the start), or the address of
    /// the ClamAV daemon every new file is checked by before anybody gets it. Changed only through
    /// its own route (`changed_only_on_its_own_screen`): switching it on tries the daemon first,
    /// and switching it off with files waiting asks for their number.
    FILES_VIRUS_CHECK: Text = {
        key: "files.virus-check",
        name: message::SETTING_FILES_VIRUS_CHECK_NAME,
        default: "",
        levels: [Organization],
        changed_by: Administrators,
        help: message::SETTING_FILES_VIRUS_CHECK_HELP,
        lockable: false,
    }
}
