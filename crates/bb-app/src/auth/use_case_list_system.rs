//! The use cases of the system pages of the organization settings (ATT-05, ATT-06): the virus
//! check and the file storage. `each_use_case!` hands its list here, and this adds these before
//! it hands the whole list on, so the list stays one list in two files.

/// Adds the use cases of the system pages to the `$listed` use cases and hands all of them to the
/// macro `$then`.
macro_rules! each_system_use_case {
    ($then:ident; $($listed:tt)*) => {
        $then! {
            $($listed)*
            /// Reads the virus check of the organization and the files that wait for it.
            virus_check(VirusCheckQuery) -> Authorized<VirusCheckView>;
            /// Asks the virus scanner at an address for its version (*Check now*).
            check_scanner(CheckScannerQuery) -> Authorized<ScannerAnswer>;
            /// Switches the virus check on or off, or changes its scanner.
            change_virus_check(ChangeVirusCheck) -> Authorized<VirusCheckView>;
            /// Reads which file storage holds the files.
            file_storage(FileStorageQuery) -> Authorized<FileStorageView>;
            /// Writes, reads and deletes a small object in the file storage (*Check now*).
            check_file_storage(FileStorageQuery) -> Authorized<StorageCheck>;
        }
    };
}
