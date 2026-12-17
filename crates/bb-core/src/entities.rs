//! The list of all entities, for the personal-data map (ADR-0015).
//!
//! Every struct with `#[derive(Entity)]` is named here once. DATA-MARKS fails when one is missing,
//! so *Download my data*, *Remove a person* and the record of processing cannot forget it.

crate::entities! {
    crate::access::Assignment,
    crate::agent::Agent,
    crate::agent::AgentGroup,
    crate::agent::AgentProject,
    crate::agent_records::Attempt,
    crate::agent_records::AttemptResult,
    crate::agent_records::HandOver,
    crate::agent_records::IssueWork,
    crate::agent_records::Proposal,
    crate::agent_records::Question,
    crate::agent_records::Review,
    crate::agent_records::RuleMatch,
    crate::agent_records::StandingRule,
    crate::access::Group,
    crate::ai::Agreement,
    crate::access::GroupMember,
    crate::access::LegacyAdministrator,
    crate::access::ProjectFieldLevel,
    crate::access::ProjectPeopleLevel,
    crate::access::ProjectTypeFieldLevel,
    crate::access::Role,
    crate::access::RoleFieldLevel,
    crate::access::RolePeopleLevel,
    crate::access::RolePermission,
    crate::access::RoleTypeFieldLevel,
    crate::access::StartingRoleDue,
    crate::access::StartingPermissionDue,
    crate::access::StartingRolesMade,
    crate::access_key::AccessKey,
    crate::backup::run::BackupRun,
    crate::backup::key_export::KeyExport,
    crate::document::Document,
    crate::document::DocumentVersion,
    crate::document::Folder,
    crate::document_restriction::RestrictionRecord,
    crate::document_restriction::RestrictionGroup,
    crate::document::links::DocumentFollower,
    crate::document::links::DocumentIssueLink,
    crate::document::ready_made::ReadyMadePage,
    crate::document::ready_made::ReadyMadePagesMade,
    crate::document::FileLock,
    crate::ai::NeverSentMark,
    crate::ai::ToolCall,
    crate::ai::UsedReference,
    crate::access_key::AccessKeyPermission,
    crate::access_key::AccessKeyProject,
    crate::oauth::OAuthClient,
    crate::oauth::OAuthCode,
    crate::oauth::OAuthGrant,
    crate::oauth::OAuthGrantProject,
    crate::oauth::OAuthToken,
    crate::oauth::OAuthWebAddress,
    crate::many_changes::ManyChangeRun,
    crate::mark::TextMark,
    crate::comment::Comment,
    crate::data_export::DataExport,
    crate::agent_request::AgentRequest,
    crate::sign_up_invitation::SignUpInvitation,
    crate::sign_up_invitation::SignUpMail,
    crate::e_mail_change::EmailChange,
    crate::comment::CommentVersion,
    crate::comment::Mention,
    crate::time::entry::StarterFieldMark,
    crate::time::entry::TimeEntry,
    crate::time::entry::TimeEntryValue,
    crate::time::entry::Timer,
    crate::edit::Draft,
    crate::edit::EditLock,
    crate::edit::EditNotice,
    crate::event::DomainEvent,
    crate::file_check::FileCheck,
    crate::files::Attachment,
    crate::files::StoredFile,
    crate::files::Upload,
    crate::follow::Follower,
    crate::handle::PersonHandle,
    crate::history::HistoryEntry,
    crate::issue::Issue,
    crate::issue::IssueAlias,
    crate::issue::AssignedPerson,
    crate::issue::IssueCounter,
    crate::issue::IssueType,
    crate::offer::Offer,
    crate::plan::record::AcceptedWarning,
    crate::plan::record::IssueTimeFactor,
    crate::dashboard::Dashboard,
    crate::dashboard::DashboardBox,
    crate::dashboard::DashboardShare,
    crate::pin::Pin,
    crate::recently_opened::Opened,
    crate::saved_search::ProjectDefaultList,
    crate::saved_search::SavedSearch,
    crate::saved_search::SearchColumn,
    crate::saved_search::SearchCardLimit,
    crate::saved_search::SearchShare,
    crate::search_mail::SearchMail,
    crate::theme::OwnTheme,
    crate::work_times::record::AwayTime,
    crate::work_times::record::ProjectShare,
    crate::work_times::record::UsualWorkDay,
    crate::working_time::record::WorkBreak,
    crate::working_time::record::WorkDay,
    crate::working_time::record::WorkPeriod,
    crate::job::Job,
    crate::layout::Layout,
    crate::layout::LayoutField,
    crate::layout::LayoutFieldRole,
    crate::layout::LayoutOffField,
    crate::layout::LayoutSection,
    crate::own_fields::FieldChoice,
    crate::own_fields::FieldIssueType,
    crate::own_fields::FieldProject,
    crate::own_fields::OwnField,
    crate::own_fields_value::StoredFieldValue,
    crate::migration::MigrationRecord,
    crate::notification::Notification,
    crate::outbox::OutboxEntry,
    crate::outbox::OutboxPosition,
    crate::person::Person,
    crate::person::PersonStanding,
    crate::backup::replay::WaitingReplayLine,
    crate::project::Project,
    crate::project::ProjectAlias,
    crate::relation::IssueParent,
    crate::relation::Relation,
    crate::relation::RelationKind,
    crate::removal::PendingRemoval,
    crate::secret::StoredSecret,
    crate::security_log::SecurityLogCheckpoint,
    crate::security_log::SecurityLogEntry,
    crate::settings::PersonSettingCounter,
    crate::settings::StoredPersonSetting,
    crate::settings::StoredSetting,
    crate::settings::PolicyVersion,
    crate::sign_in::BackupCode,
    crate::sign_in::Invitation,
    crate::sign_in::PasswordLogin,
    crate::sign_in::SetupCode,
    crate::sign_in::SignInSession,
    crate::sign_in::StoredPasskey,
    crate::sign_in::TwoStep,
    crate::tags::IssueLabel,
    crate::project_release::Release,
    crate::project_release::IssueFoundIn,
    crate::tags::IssueTag,
    crate::tags::Label,
    crate::tags::LabelGroup,
    crate::tags::Tag,
    crate::text_index::IndexedText,
    crate::text_index::FileText,
    crate::walk_index::HistoryRowNamingPerson,
    crate::walk_index::RowNamingPerson,
    crate::tags::TagProject,
    crate::workflow::StoredChange,
    crate::workflow::StoredStatus,
    crate::workflow::Workflow,
    crate::workflow::WorkflowUse,
}

#[cfg(test)]
mod tests {
    use super::ALL;
    use crate::personal::Personal;

    #[test]
    fn priv_02_names_are_unique_and_every_field_has_a_mark() {
        let mut names = std::collections::HashSet::new();
        for entity in ALL {
            assert!(
                names.insert(entity.name()),
                "{} is listed twice",
                entity.name()
            );
            assert!(!entity.fields().is_empty(), "{}", entity.name());
            for field in entity.fields() {
                // A mark is either personal data with its category and basis, or not personal.
                assert!(matches!(
                    field.personal_data(),
                    Personal::Yes { .. } | Personal::No
                ));
            }
        }
    }

    #[test]
    fn the_person_entity_marks_id_name_address_and_creation_as_personal() {
        let person = ALL.iter().find(|entity| entity.name() == "Person").unwrap();
        assert_eq!(person.personal_count(), 4);
    }

    #[test]
    fn priv_03_every_kind_that_names_a_person_has_a_plain_name_of_its_own() {
        let mut seen = std::collections::HashSet::new();
        for entity in ALL {
            let names_a_person = !entity.person_links().links().is_empty();
            let title = entity
                .title()
                .map(|key| crate::message::Message::from(key).render());
            assert_eq!(title.is_some(), names_a_person, "{}", entity.name());
            let Some(title) = title else { continue };
            // A name a person reads in a list, before a colon and a count: short, no sentence.
            assert!(
                !title.is_empty() && !title.ends_with('.') && title.split(' ').count() <= 6,
                "{}: {title}",
                entity.name()
            );
            assert!(seen.insert(title.clone()), "{title} names two kinds");
        }
    }

    #[test]
    fn priv_03_every_field_of_a_kind_that_names_a_person_has_a_plain_title_of_its_own() {
        for entity in ALL {
            let shown = entity.title().is_some();
            let mut seen = std::collections::HashSet::new();
            for field in entity.fields() {
                let title = field
                    .title()
                    .map(|key| crate::message::Message::from(key).render());
                // Only a kind that a list shows has column titles; the others have none.
                assert_eq!(title.is_some(), shown, "{}.{}", entity.name(), field.name());
                let Some(title) = title else { continue };
                // A column header: short, no sentence, no name from the code.
                assert!(
                    !title.is_empty()
                        && !title.ends_with('.')
                        && !title.contains('_')
                        && title.split(' ').count() <= 8,
                    "{}.{}: {title}",
                    entity.name(),
                    field.name()
                );
                assert!(
                    seen.insert(title.clone()),
                    "{}: {title} titles two columns",
                    entity.name()
                );
            }
        }
    }
}
