//! The use cases of the links, follows and ready-made pages of documents (DOC-04, DOC-06,
//! ISS-07). `each_use_case!` hands its list here, and this adds these before it hands the whole list
//! on to `each_system_use_case!`, so the list stays one list in three files.

/// Adds the use cases of the links, follows and ready-made pages of documents to the `$listed` use
/// cases and hands all of them on.
macro_rules! each_document_use_case {
    ($then:ident; $($listed:tt)*) => {
        each_system_use_case! { $then;
            $($listed)*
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
        }
    };
}
