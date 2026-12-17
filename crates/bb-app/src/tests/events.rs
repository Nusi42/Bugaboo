//! Every command use case appends its domain event (ADR-0007, M1-F18), run against the in-memory
//! store.
//!
//! ARCH-EVENTS reads the code and finds every command use case: an `async fn` of `bb-app` with
//! the context whose input type does not end in `Query`, and its body must call `record_change`.
//! This test runs each of them: one scenario per use case (`scenarios.rs`), and the table below
//! must name every command of `AuthApi` and the two the server calls itself, and nothing else.
//! The check also finds a command that is missing from the table (the names in it are strings of
//! this file).

use std::future::Future;
use std::pin::Pin;

use super::corrections as sco;
use super::data_exports as sde;
use super::releases as srl;
use super::runs as sru;
use super::scenarios::{self as s, Added};
use super::scenarios_ai as sai;
use super::scenarios_dashboards as sdb;
use super::scenarios_document_links as sdl;
use super::scenarios_documents as sdo;
use super::scenarios_fields as sf;
use super::scenarios_files as sfi;
use super::scenarios_issues as si;
use super::scenarios_layouts as sl;
use super::scenarios_never_sent as snv;
use super::scenarios_notifications as sn;
use super::scenarios_pins as spn;
use super::scenarios_plan as spl;
use super::scenarios_relations as sr;
use super::scenarios_search_mail as ssm;
use super::scenarios_searches as ss;
use super::scenarios_tags as st;
use super::scenarios_themes as sth;
use super::scenarios_time as sti;
use super::scenarios_work_times as swt;
use super::scenarios_workflows as sw;
use super::scenarios_working_hours as swh;
use super::world::{Outcome, World};
use crate::auth::USE_CASES;

/// A scenario: starts from a world that has its first administrator, and says how many events the
/// call under test appended.
type Scenario = for<'a> fn(&'a World) -> Pin<Box<dyn Future<Output = Added> + 'a>>;

/// The use cases the server calls itself, at every start, and not through `AuthApi`.
const SYSTEM_USE_CASES: [&str; 11] = [
    "clean_old_grants",
    "issue_setup_code",
    "create_starting_roles",
    "create_starting_issue_types",
    "create_starting_relation_kinds",
    "create_starting_workflows",
    "create_missing_handles",
    "create_starter_time_fields",
    "create_ready_made_pages",
    "delete_old_away_times",
    "delete_work_times_of_person",
];

/// The table: the name of the use case and its scenario. One line per command use case.
macro_rules! table {
    ($($name:literal => $scenario:path),+ $(,)?) => {
        const TABLE: &[(&str, Scenario)] = &[
            $(($name, |world| Box::pin($scenario(world)))),+
        ];
    };
}

table! {
    "sign_in" => s::sign_in_scenario,
    "second_step" => s::second_step_scenario,
    "passkey_second_step" => s::passkey_second_step_scenario,
    "passkey_sign_in" => s::passkey_sign_in_scenario,
    "sign_out" => s::sign_out_scenario,
    "sign_out_everywhere" => s::sign_out_everywhere_scenario,
    "end_session" => s::end_session_scenario,
    "change_password" => s::change_password_scenario,
    "start_code_app" => s::start_code_app_scenario,
    "confirm_code_app" => s::confirm_code_app_scenario,
    "remove_code_app" => s::remove_code_app_scenario,
    "renew_backup_codes" => s::renew_backup_codes_scenario,
    "add_passkey" => s::add_passkey_scenario,
    "remove_passkey" => s::remove_passkey_scenario,
    "create_invitation" => s::create_invitation_scenario,
    "revoke_invitation" => s::revoke_invitation_scenario,
    "accept_invitation" => s::accept_invitation_scenario,
    "sign_up" => s::sign_up_scenario,
    "change_sign_up_policy" => s::change_sign_up_policy_scenario,
    "complete_setup" => s::complete_setup_scenario,
    "issue_setup_code" => s::issue_setup_code_scenario,
    "create_starting_roles" => s::create_starting_roles_scenario,
    "create_group" => s::create_group_scenario,
    "rename_group" => s::rename_group_scenario,
    "delete_group" => s::delete_group_scenario,
    "add_group_member" => s::add_group_member_scenario,
    "remove_group_member" => s::remove_group_member_scenario,
    "create_role" => s::create_role_scenario,
    "copy_role" => s::copy_role_scenario,
    "change_role" => s::change_role_scenario,
    "delete_role" => s::delete_role_scenario,
    "reset_role" => s::reset_role_scenario,
    "assign_role" => s::assign_role_scenario,
    "remove_assignment" => s::remove_assignment_scenario,
    "set_level" => s::set_field_level_scenario,
    "set_level" => s::set_people_level_scenario,
    "create_project" => s::create_project_scenario,
    "change_setting" => s::change_setting_scenario,
    "reset_setting" => s::reset_setting_scenario,
    "lock_setting" => s::lock_setting_scenario,
    "create_agent" => super::agents::create_agent_scenario,
    "create_several_agents" => super::several_agents::create_several_agents_scenario,
    "create_keys_of_agents" => super::organization_agents::create_keys_of_agents_scenario,
    "create_agent_of_the_organization" =>
        super::organization_agents::create_agent_of_the_organization_scenario,
    "change_agent_of_the_organization" =>
        super::organization_agents::change_agent_of_the_organization_scenario,
    "ask_for_agents" => super::agent_requests::ask_for_agents_scenario,
    "approve_agent_requests" => super::agent_requests::approve_agent_requests_scenario,
    "decline_agent_request" => super::agent_requests::decline_agent_request_scenario,
    "collect_agent_keys" => super::agent_requests::collect_agent_keys_scenario,
    "hand_over" => super::agent_work_scenarios::hand_over_scenario,
    "create_standing_rule" => super::agent_work_rules::create_standing_rule_scenario,
    "change_standing_rule" => super::agent_work_rules::change_standing_rule_scenario,
    "propose_change" => super::agent_work_rules::propose_change_scenario,
    "decide_proposal" => super::agent_work_rules::decide_proposal_scenario,
    "take_work" => super::agent_work_scenarios::take_work_scenario,
    "report_attempt" => super::agent_work_scenarios::report_attempt_scenario,
    "ask_question" => super::agent_work_scenarios::ask_question_scenario,
    "attach_result" => super::agent_work_scenarios::attach_result_scenario,
    "end_attempt" => super::agent_work_scenarios::end_attempt_scenario,
    "answer_question" => super::agent_work_scenarios::answer_question_scenario,
    "approve_plan" => super::agent_work_scenarios::approve_plan_scenario,
    "review_work" => super::agent_work_scenarios::review_work_scenario,
    "look_at_work" => super::agent_work_scenarios::look_at_work_scenario,
    "rename_agent" => super::agents::rename_agent_scenario,
    "change_agent" => super::agents::change_agent_scenario,
    "set_agent_limits" => super::agents_limits::set_agent_limits_scenario,
    "set_agent_switches" => super::agents_switches::set_agent_switches_scenario,
    "take_back_offer" => super::agents_offers::take_back_offer_scenario,
    "stop_all_agents" => super::agents::stop_all_agents_scenario,
    "hand_agent" => super::agents::hand_agent_scenario,
    "accept_agent" => super::agents::accept_agent_scenario,
    "start_app_session" => super::oauth_scenarios::start_app_session_scenario,
    "end_app_runs" => super::oauth_scenarios::end_app_runs_scenario,
    "register_app" => super::oauth_scenarios::register_app_scenario,
    "decide_authorization" => super::oauth_scenarios::decide_authorization_scenario,
    "exchange_token" => super::oauth_scenarios::exchange_token_scenario,
    "take_back" => super::oauth_scenarios::take_back_scenario,
    "add_web_address" => super::oauth_scenarios::add_web_address_scenario,
    "create_backup" => super::backups::create_backup_scenario,
    "change_backup_encryption" => super::backup_encryption::change_backup_encryption_scenario,
    "remove_web_address" => super::oauth_scenarios::remove_web_address_scenario,
    "clean_old_grants" => super::oauth_scenarios::clean_old_grants_scenario,
    "create_access_key" => s::create_access_key_scenario,
    "delete_access_key" => s::delete_access_key_scenario,
    "change_project" => s::change_project_scenario,
    "move_project" => s::move_project_scenario,
    "ask_to_finish" => s::ask_to_finish_scenario,
    "edit_anyway" => s::edit_anyway_scenario,
    "release_stuck_lock" => s::release_stuck_lock_scenario,
    "create_issue" => si::create_issue_scenario,
    "move_issue" => si::move_issue_scenario,
    "move_dates" => si::move_dates_scenario,
    "set_time_factor" => spl::set_time_factor_scenario,
    "accept_warning" => spl::accept_warning_scenario,
    "apply_many_changes" => si::apply_many_changes_scenario,
    "undo_run" => sru::undo_run_scenario,
    "change_issue" => si::change_issue_scenario,
    "save_description" => si::save_description_scenario,
    "delete_issue" => si::delete_issue_scenario,
    "restore_issue" => si::restore_issue_scenario,
    "create_issue_type" => si::create_issue_type_scenario,
    "change_issue_type" => si::change_issue_type_scenario,
    "change_offers" => si::change_offers_scenario,
    "set_never_sent" => snv::set_never_sent_scenario,
    "create_starting_issue_types" => si::create_starting_issue_types_scenario,
    "create_relation_kind" => sr::create_relation_kind_scenario,
    "change_relation_kind" => sr::change_relation_kind_scenario,
    "create_starting_relation_kinds" => sr::create_starting_relation_kinds_scenario,
    "add_relation" => sr::add_relation_scenario,
    "remove_relation" => sr::remove_relation_scenario,
    "set_parent" => sr::set_parent_scenario,
    "add_comment" => sr::add_comment_scenario,
    "save_comment" => sr::save_comment_scenario,
    "delete_comment" => sr::delete_comment_scenario,
    "restore_comment" => sr::restore_comment_scenario,
    "read_notifications" => sn::read_notifications_scenario,
    "change_handle" => sn::change_handle_scenario,
    "create_missing_handles" => sn::create_missing_handles_scenario,
    "set_mail_password" => sn::set_mail_password_scenario,
    "send_test_email" => sn::send_test_email_scenario,
    "change_ai_setup" => sai::change_ai_setup_scenario,
    "set_ai_key" => sai::set_ai_key_scenario,
    "confirm_ai_agreement" => sai::confirm_ai_agreement_scenario,
    "change_project_ai" => sai::change_project_ai_scenario,
    "try_ai_provider" => sai::try_ai_provider_scenario,
    "apply_proposal" => super::assistant::apply_proposal_scenario,
    "follow_issue" => sr::follow_issue_scenario,
    "unfollow_issue" => sr::unfollow_issue_scenario,
    "create_field" => sf::create_field_scenario,
    "change_field" => sf::change_field_scenario,
    "add_choice" => sf::add_choice_scenario,
    "change_choice" => sf::change_choice_scenario,
    "reorder_choices" => sf::reorder_choices_scenario,
    "combine_choices" => sf::combine_choices_scenario,
    "save_field_text" => sf::save_field_text_scenario,
    "add_tag" => st::add_tag_scenario,
    "remove_tag" => st::remove_tag_scenario,
    "change_tag" => st::change_tag_scenario,
    "combine_tags" => st::combine_tags_scenario,
    "create_label_group" => st::create_label_group_scenario,
    "change_label_group" => st::change_label_group_scenario,
    "create_label" => st::create_label_scenario,
    "change_label" => st::change_label_scenario,
    "combine_labels" => st::combine_labels_scenario,
    "add_label" => st::add_label_scenario,
    "remove_label" => st::remove_label_scenario,
    "finish_upload" => sfi::finish_upload_scenario,
    "delete_attachment" => sfi::delete_attachment_scenario,
    "restore_attachment" => sfi::restore_attachment_scenario,
    "change_virus_check" => sfi::change_virus_check_scenario,
    "create_layout" => sl::create_layout_scenario,
    "save_layout" => sl::save_layout_scenario,
    "delete_layout" => sl::delete_layout_scenario,
    "ask_for_my_data" => sde::ask_for_my_data_scenario,
    "ask_for_someones_data" => sde::ask_for_someones_data_scenario,
    "switch_off" => super::switch_off::switch_off_scenario,
    "switch_on" => super::switch_off::switch_on_scenario,
    "change_my_name" => sco::change_my_name_scenario,
    "ask_e_mail_change" => sco::ask_e_mail_change_scenario,
    "confirm_e_mail_change" => sco::confirm_e_mail_change_scenario,
    "correct_name" => sco::correct_name_scenario,
    "correct_e_mail" => sco::correct_e_mail_scenario,
    "remove_person" => super::removal::remove_person_scenario,
    "create_theme" => sth::create_theme_scenario,
    "save_theme" => sth::save_theme_scenario,
    "copy_theme" => sth::copy_theme_scenario,
    "upload_theme" => sth::upload_theme_scenario,
    "delete_theme" => sth::delete_theme_scenario,
    "create_starting_workflows" => sw::create_starting_workflows_scenario,
    "create_workflow" => sw::create_workflow_scenario,
    "use_workflow" => sw::use_workflow_scenario,
    "publish_workflow" => sw::publish_workflow_scenario,
    "delete_workflow" => sw::delete_workflow_scenario,
    "save_search" => ss::save_search_scenario,
    "change_search" => ss::change_search_scenario,
    "share_search" => ss::share_search_scenario,
    "stop_sharing_search" => ss::stop_sharing_search_scenario,
    "delete_search" => ss::delete_search_scenario,
    "set_search_mail" => ssm::set_search_mail_scenario,
    "stop_search_mail" => ssm::stop_search_mail_scenario,
    "restore_search" => ss::restore_search_scenario,
    "pin_to_sidebar" => spn::pin_to_sidebar_scenario,
    "unpin" => spn::unpin_scenario,
    "order_pins" => spn::order_pins_scenario,
    "create_release" => srl::create_release_scenario,
    "change_release" => srl::change_release_scenario,
    "delete_release" => srl::delete_release_scenario,
    "restore_release" => srl::restore_release_scenario,
    "create_document" => sdo::create_document_scenario,
    "change_document" => sdo::change_document_scenario,
    "delete_document" => sdo::delete_document_scenario,
    "restore_document" => sdo::restore_document_scenario,
    "restrict_document" => sdo::restrict_document_scenario,
    "save_page" => sdo::save_page_scenario,
    "link_document" => sdl::link_document_scenario,
    "unlink_document" => sdl::unlink_document_scenario,
    "follow_document" => sdl::follow_document_scenario,
    "unfollow_document" => sdl::unfollow_document_scenario,
    "create_ready_made_pages" => sdl::create_ready_made_pages_scenario,
    "create_ready_made_page" => sdl::create_ready_made_page_scenario,
    "change_ready_made_page" => sdl::change_ready_made_page_scenario,
    "save_ready_made_page" => sdl::save_ready_made_page_scenario,
    "delete_ready_made_page" => sdl::delete_ready_made_page_scenario,
    "finish_document_upload" => sdo::finish_document_upload_scenario,
    "restore_version" => sdo::restore_version_scenario,
    "delete_version" => sdo::delete_version_scenario,
    "lock_file" => sdo::lock_file_scenario,
    "unlock_file" => sdo::unlock_file_scenario,
    "ask_to_finish_file" => sdo::ask_to_finish_file_scenario,
    "save_copy" => ss::save_copy_scenario,
    "set_project_list" => ss::set_project_list_scenario,
    "create_dashboard" => sdb::create_dashboard_scenario,
    "change_dashboard" => sdb::change_dashboard_scenario,
    "share_dashboard" => sdb::share_dashboard_scenario,
    "stop_sharing_dashboard" => sdb::stop_sharing_dashboard_scenario,
    "delete_dashboard" => sdb::delete_dashboard_scenario,
    "restore_dashboard" => sdb::restore_dashboard_scenario,
    "copy_dashboard" => sdb::copy_dashboard_scenario,
    "home" => sdb::home_scenario,
    "create_starter_time_fields" => sti::create_starter_time_fields_scenario,
    "start_timer" => sti::start_timer_scenario,
    "stop_timer" => sti::stop_timer_scenario,
    "switch_timer" => sti::switch_timer_scenario,
    "change_start_time" => sti::change_start_time_scenario,
    "throw_away_timer" => sti::throw_away_timer_scenario,
    "add_time" => sti::add_time_scenario,
    "change_time_entry" => sti::change_time_entry_scenario,
    "delete_time_entry" => sti::delete_time_entry_scenario,
    "start_work_day" => swh::start_work_day_scenario,
    "tap_work_day" => swh::tap_work_day_scenario,
    "change_work_day" => swh::change_work_day_scenario,
    "delete_old_records" => swh::delete_old_records_scenario,
    "change_usual_days" => swt::change_usual_days_scenario,
    "enter_away_time" => swt::enter_away_time_scenario,
    "change_away_time" => swt::change_away_time_scenario,
    "remove_away_time" => swt::remove_away_time_scenario,
    "set_share" => swt::set_share_scenario,
    "delete_old_away_times" => swt::delete_old_away_times_scenario,
    "delete_work_times_of_person" => swt::delete_work_times_of_person_scenario,
}

#[test]
fn adr_0007_the_table_names_every_command_use_case_and_nothing_else() {
    let mut commands: Vec<&str> = USE_CASES
        .iter()
        .filter(|(_, input)| !input.ends_with("Query"))
        .map(|(name, _)| *name)
        .chain(SYSTEM_USE_CASES)
        .collect();
    commands.sort_unstable();
    let mut named: Vec<&str> = TABLE.iter().map(|(name, _)| *name).collect();
    named.sort_unstable();
    assert_eq!(
        named, commands,
        "the scenarios and the command use cases differ"
    );
}

#[tokio::test]
async fn adr_0007_every_command_use_case_appends_its_event() -> Outcome {
    for (name, scenario) in TABLE {
        let world = World::with_ai_apps_and_agents().await?;
        let added = scenario(&world)
            .await
            .map_err(|error| format!("{name}: {error}"))?;
        // The swap of a code for tokens appends none: a plain renewal of a token is not logged one
        // by one, the last use of the grant says it (ADR-0042, decision 6). Nor does the
        // registration of an app, which anybody may make: the security log has it, and the
        // history of the organization has no person to name.
        if matches!(*name, "exchange_token" | "register_app") {
            assert_eq!(added, 0, "{name} appended {added} events");
            continue;
        }
        assert!(added >= 1, "{name} appended no event");
        // A change is one event; only the start of the program may make several changes at once,
        // and a move, which also writes the event of the new readable ID (a code that is given
        // out inside the change cannot be in the event written before it).
        match *name {
            "create_starting_roles" => {}
            // A move also writes the event of the new readable ID; the starter fields of time
            // entries are one change for each of the two fields; an undo of a run is the event of
            // the undo on the run and the event of the one issue it puts back. A session of an app
            // also writes the event of the run, and ending one the event that ends the run: the use
            // case adds the fact that the session began or ended.
            "move_issue"
            | "create_starter_time_fields"
            | "undo_run"
            | "start_app_session"
            | "end_app_runs"
            // Taking an issue also opens the run of its attempt.
            | "take_work"
            // Keys of several agents write an event for each key: two in its scenario.
            | "create_keys_of_agents" => {
                assert_eq!(added, 2, "{name} appended {added} events");
            }
            // The end of an attempt closes the run and writes the one comment that says the result
            // is ready.
            // *Move the dates* of several issues opens its run, changes each issue (one event
            // for the one issue of this scenario) and closes the run.
            // An approval writes an event for each agent of the request (two in its scenario) and
            // one for the request; a pickup one for each key and one for the request.
            "end_attempt" | "move_dates" | "approve_agent_requests" | "collect_agent_keys" => {
                assert_eq!(added, 3, "{name} appended {added} events");
            }
            // *Create several agents* writes an event for each agent and each key: two of each in
            // its scenario.
            "create_several_agents" => {
                assert_eq!(added, 4, "{name} appended {added} events");
            }
            _ => assert_eq!(added, 1, "{name} appended {added} events"),
        }
    }
    Ok(())
}
