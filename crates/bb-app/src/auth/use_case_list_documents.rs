//! The use cases of the documents of the projects, with their links, follows and ready-made pages
//! (DOC-01, DOC-02, DOC-04, DOC-06, DOC-07, DOC-08, ISS-07). `each_use_case!` hands its list here,
//! and this adds these before it hands the whole list on to `each_system_use_case!`, so the list
//! stays one list in three files.

/// Adds the use cases of documents to the `$listed` use cases and hands all of them on.
macro_rules! each_document_use_case {
    ($then:ident; $($listed:tt)*) => {
        each_system_use_case! { $then;
            $($listed)*
            /// Lists what a folder of a project's documents holds, or the top of them.
            documents(DocumentsQuery) -> Authorized<DocumentsPage>;
            /// What is in the trash of a project's documents.
            documents_trash(TrashQuery) -> Authorized<TrashPage>;
            /// One folder or document of a project.
            document(DocumentQuery) -> Authorized<DocumentView>;
            /// The versions of a document, newest first.
            document_versions(DocumentVersionsQuery) -> Authorized<VersionPage>;
            /// The folders and documents that hold some words, a page at a time.
            search_documents(DocumentSearchQuery) -> Authorized<DocumentHitPage>;
            /// Makes a folder or a page.
            create_document(CreateDocument) -> Authorized<DocumentView>;
            /// Renames or moves a folder or a document.
            change_document(ChangeDocument) -> Authorized<DocumentView>;
            /// Puts a folder with what it holds, or a document, into the trash.
            delete_document(DeleteDocument) -> Authorized<DocumentView>;
            /// Takes a folder or a document out of the trash.
            restore_document(DeleteDocument) -> Authorized<DocumentView>;
            /// Restricts a folder or a document to chosen groups, or takes the restriction away.
            restrict_document(RestrictDocument) -> Authorized<DocumentView>;
            /// Saves the text of a page under its edit lock: a new version.
            save_page(SavePage) -> Authorized<DocumentView>;
            /// Starts an upload of a new file of the documents or of a new version of one.
            start_document_upload(StartDocumentUploadQuery) -> Authorized<UploadView>;
            /// Finishes an upload of the documents: a new file or a new version.
            finish_document_upload(FinishDocumentUpload) -> Authorized<DocumentView>;
            /// Opens a file of the documents, or its preview, through its signed link.
            download_document_file(DownloadQuery) -> FileDownload;
            /// Two versions of a document side by side (*Compare*).
            compare_versions(CompareVersionsQuery) -> Authorized<VersionComparison>;
            /// Makes a new version of a document from an old one (*Restore*).
            restore_version(RestoreVersion) -> Authorized<DocumentView>;
            /// Deletes one older version of a document for good (*Delete this version*).
            delete_version(DeleteVersion) -> Authorized<DocumentView>;
            /// Locks a file for editing.
            lock_file(FileLockChange) -> Authorized<DocumentView>;
            /// Ends the lock for editing of a file (*Unlock*).
            unlock_file(FileLockChange) -> Authorized<DocumentView>;
            /// Asks the holder of a file's lock to finish.
            ask_to_finish_file(FileLockChange) -> Authorized<Done>;
            /// The issues a document is linked to, as the reader sees them (*Related issues*).
            document_issues(DocumentIssuesQuery) -> Authorized<RelatedIssues>;
            /// The documents an issue is linked to, as the reader may see them (*Documents*).
            issue_documents(IssueDocumentsQuery) -> Authorized<IssueDocuments>;
            /// Links a document and an issue by hand.
            link_document(LinkDocument) -> Done;
            /// Takes a link by hand between a document and an issue away.
            unlink_document(LinkDocument) -> Done;
            /// Follows a document.
            follow_document(FollowDocument) -> Done;
            /// Stops following a document.
            unfollow_document(FollowDocument) -> Done;
            /// The ready-made pages of the organization.
            ready_made_pages(ReadyMadePagesQuery) -> Authorized<ReadyMadePages>;
            /// One ready-made page with its text.
            ready_made_page(ReadyMadePageQuery) -> Authorized<ReadyMadePageView>;
            /// Adds a ready-made page.
            create_ready_made_page(CreateReadyMadePage) -> Authorized<ReadyMadePageView>;
            /// Renames a ready-made page or moves it in the list.
            change_ready_made_page(ChangeReadyMadePage) -> Authorized<ReadyMadePageView>;
            /// Saves the text of a ready-made page under its edit lock.
            save_ready_made_page(SaveReadyMadePage) -> Authorized<ReadyMadePageView>;
            /// Removes a ready-made page.
            delete_ready_made_page(DeleteReadyMadePage) -> Done;
        }
    };
}
