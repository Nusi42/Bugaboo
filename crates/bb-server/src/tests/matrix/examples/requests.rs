//! The requests the matrix sends for an example: what each kind of route is asked with.

use super::*;

/// A route that judges the record it names, as the example names the target project.
pub(super) const ON_THE_TARGET: Quirk =
    Quirk::OnTheTargetProject(Permission::ChangeProjectSettings);

/// A route of the person's own state about an issue: the issue must be one they may see.
pub(super) const SEES_THE_ISSUE: Quirk = Quirk::OnTheTargetProject(Permission::SeeIssues);

/// An ID that no invitation, session, passkey or access key has (the random kind: a time-ordered
/// one would not be an ID of these, and the route would say "not found" before it looked at
/// anything).
pub(crate) const NOBODYS_RANDOM_ID: &str = "5b0f6a3e-2d1c-4e8a-9f77-0a1b2c3d4e5f";
/// An ID ordered by time (UUID version 7) that nothing has: what a request names where an ID of a
/// record ordered by time is asked for, so the request is taken and finds nothing (M10-F206).
pub(crate) const NOBODYS_ORDERED_ID: &str = "01890a5d-ac96-774b-bcce-b302099a8057";

/// A short name that no other call of the matrix used, for a project to make.
pub(super) fn unique_short_name(fixture: &Fixture<'_>) -> String {
    let mut number = fixture.next_number();
    let mut letters = String::from("Z");
    loop {
        // `A` to `J` for the digits: a short name is capital letters and digits.
        letters.push(char::from(b'A' + u8::try_from(number % 10).unwrap_or(0)));
        number /= 10;
        if number == 0 {
            return letters;
        }
    }
}

/// The routes of everybody and of whoever is signed in.
pub(super) fn open_request(operation: &str) -> Result<Option<Request>, Failure> {
    let wrong = "not the password";
    Ok(Some(match operation {
        // Open to everybody.
        "getStatus" => ("GET", "/api/v1/status".into(), None),
        "getOpenApi" => ("GET", "/api/v1/openapi.json".into(), None),
        "getAuthStatus" => ("GET", "/api/v1/auth/status".into(), None),
        "completeSetup" => (
            "POST",
            "/api/v1/auth/setup".into(),
            Some(
                json!({"code": "not the code", "name": "Eve", "email": "eve@example.test", "password": PASSWORD}),
            ),
        ),
        "signIn" => (
            "POST",
            "/api/v1/auth/sign-in".into(),
            Some(json!({"email": "nobody@example.test", "password": wrong})),
        ),
        "signUp" => (
            "POST",
            "/api/v1/auth/sign-up".into(),
            Some(json!({"email": "newcomer@example.test"})),
        ),
        "startPasskeySignIn" => ("POST", "/api/v1/auth/passkey/sign-in/options".into(), None),
        "signInWithPasskey" => (
            "POST",
            "/api/v1/auth/passkey/sign-in".into(),
            Some(json!({"challenge_id": "none", "credential": {}})),
        ),
        "lookUpInvitation" => (
            "POST",
            "/api/v1/auth/invitations/lookup".into(),
            Some(json!({"secret": "not a secret"})),
        ),
        "acceptInvitation" => (
            "POST",
            "/api/v1/auth/invitations/accept".into(),
            Some(json!({"secret": "not a secret", "name": "Bob", "password": PASSWORD})),
        ),
        // Whoever is signed in, and the choices a person makes for themselves.
        "listMySettings" => ("GET", "/api/v1/me/settings".into(), None),
        "getImageHosts" => ("GET", "/api/v1/content/image-hosts".into(), None),
        "changeMySetting" => (
            "PUT",
            "/api/v1/me/settings/appearance.mode".into(),
            Some(json!({"value": "dark"})),
        ),
        "resetMySetting" => ("DELETE", "/api/v1/me/settings/appearance.mode".into(), None),
        "getMe" => ("GET", "/api/v1/auth/me".into(), None),
        "getAbout" => ("GET", "/api/v1/about".into(), None),
        "listAboutParts" => ("GET", "/api/v1/about/parts".into(), None),
        // A file the build does not carry, so the row is the same whether or not this build has them.
        "downloadAboutFile" => ("GET", "/api/v1/about/files/nothing".into(), None),
        // The person's own handle: their own data, so only a session reaches it.
        "getMyHandle" => ("GET", "/api/v1/me/handle".into(), None),
        "changeMyHandle" => (
            "PUT",
            "/api/v1/me/handle".into(),
            Some(json!({"handle": "somebody.new"})),
        ),
        // The person's own name and address (PRIV-06): only a session reaches them. The address is
        // asked for with a wrong password (and e-mail is off in the matrix), so nothing changes.
        "changeMyName" => (
            "PUT",
            "/api/v1/me/name".into(),
            Some(json!({"name": "Somebody New"})),
        ),
        "askEmailChange" => (
            "POST",
            "/api/v1/me/e-mail-change".into(),
            Some(json!({"new_email": "somebody.new@example.test", "password": wrong})),
        ),
        // A link that is no link: the route needs no session, and opens nothing for anybody.
        "confirmEmailChange" => (
            "POST",
            "/api/v1/auth/e-mail-change/confirm".into(),
            Some(json!({"secret": "not a secret"})),
        ),
        // The person's own notifications.
        "listNotifications" => ("GET", "/api/v1/notifications".into(), None),
        "getUnreadCount" => ("GET", "/api/v1/notifications/unread".into(), None),
        "markNotificationsRead" => (
            "POST",
            "/api/v1/notifications/read".into(),
            Some(json!({"up_to": "01900000-0000-7000-8000-000000000000"})),
        ),
        "signOut" => ("POST", "/api/v1/auth/sign-out".into(), None),
        _ => return Ok(None),
    }))
}

/// A person's own sign-in data and access keys.
pub(super) async fn own_request(
    operation: &str,
    actor: Actor,
    browser: &mut Browser,
) -> Result<Option<Request>, Failure> {
    let wrong = "not the password";
    Ok(Some(match operation {
        // A person's own sign-in data.
        "listSessions" => ("GET", "/api/v1/auth/sessions".into(), None),
        "signOutEverywhere" => ("DELETE", "/api/v1/auth/sessions".into(), None),
        "endSession" => {
            // The session of the actor, so ending it is what it would be; nobody has one.
            let id = if actor.signed_in() {
                let sessions = browser.send("GET", "/api/v1/auth/sessions", None).await?;
                sessions.body["sessions"]
                    .as_array()
                    .and_then(|list| list.iter().find(|session| session["current"] == true))
                    .and_then(|session| session["id"].as_str())
                    .unwrap_or(NOBODYS_RANDOM_ID)
                    .to_owned()
            } else {
                NOBODYS_RANDOM_ID.to_owned()
            };
            ("DELETE", format!("/api/v1/auth/sessions/{id}"), None)
        }
        "changePassword" => (
            "POST",
            "/api/v1/auth/password".into(),
            Some(json!({"current_password": wrong, "new_password": OTHER_PASSWORD})),
        ),
        "getTwoStep" => ("GET", "/api/v1/auth/two-step".into(), None),
        "startCodeApp" => (
            "POST",
            "/api/v1/auth/two-step/code-app".into(),
            Some(json!({"password": wrong})),
        ),
        "confirmCodeApp" => (
            "POST",
            "/api/v1/auth/two-step/code-app/confirm".into(),
            Some(json!({"code": "000000", "password": wrong})),
        ),
        "removeCodeApp" => (
            "POST",
            "/api/v1/auth/two-step/code-app/remove".into(),
            Some(json!({"password": wrong})),
        ),
        "renewBackupCodes" => (
            "POST",
            "/api/v1/auth/two-step/backup-codes".into(),
            Some(json!({"password": wrong})),
        ),
        "startAddPasskey" => (
            "POST",
            "/api/v1/auth/passkeys/options".into(),
            Some(json!({"password": wrong})),
        ),
        "addPasskey" => (
            "POST",
            "/api/v1/auth/passkeys".into(),
            Some(
                json!({"challenge_id": "none", "credential": {}, "label": "Key", "password": wrong}),
            ),
        ),
        "removePasskey" => (
            "POST",
            format!("/api/v1/auth/passkeys/{NOBODYS_RANDOM_ID}/remove"),
            Some(json!({"password": wrong})),
        ),
        "finishSignInWithCode" => (
            "POST",
            "/api/v1/auth/second-step".into(),
            Some(json!({"code": "000000"})),
        ),
        "startSecondStepWithPasskey" => (
            "POST",
            "/api/v1/auth/second-step/passkey/options".into(),
            None,
        ),
        "finishSignInWithPasskey" => (
            "POST",
            "/api/v1/auth/second-step/passkey".into(),
            Some(json!({"challenge_id": "none", "credential": {}})),
        ),
        // The access keys of a person: their own sign-in data, which a key never reaches.
        "listAccessKeys" => ("GET", "/api/v1/access-keys".into(), None),
        "createAccessKey" => (
            "POST",
            "/api/v1/access-keys".into(),
            Some(json!({"password": wrong, "name": "Made by the matrix", "choice": "see-only"})),
        ),
        "deleteAccessKey" => (
            "DELETE",
            format!("/api/v1/access-keys/{NOBODYS_RANDOM_ID}"),
            None,
        ),
        "getAccessKeyRules" => ("GET", "/api/v1/access-keys/rules".into(), None),
        "listProjectChoices" => ("GET", "/api/v1/access-keys/project-choices".into(), None),
        _ => return Ok(None),
    }))
}

/// The organization.
pub(super) async fn organization_request(
    fixture: &Fixture<'_>,
    operation: &str,
) -> Result<Option<Request>, Failure> {
    Ok(Some(match operation {
        // The organization.
        "listInvitations" => ("GET", "/api/v1/auth/invitations".into(), None),
        "createInvitation" => (
            "POST",
            "/api/v1/auth/invitations".into(),
            Some(json!({"email": format!("invited{}@example.test", fixture.next_number())})),
        ),
        "takeBackInvitation" => {
            // An invitation that is there, so a person who is let in takes a real one back.
            let made = fixture
                .rig()
                .api()
                .create_invitation(
                    Rig::info(),
                    CreateInvitation {
                        session_token: fixture.admin_session().to_owned(),
                        email: format!("to-revoke{}@example.test", fixture.next_number()),
                    },
                )
                .await
                .map_err(|error| error.to_string())?
                .into_value();
            (
                "DELETE",
                format!("/api/v1/auth/invitations/{}", made.invitation.id),
                None,
            )
        }
        "listOrganizationSettings" => ("GET", "/api/v1/settings".into(), None),
        "setMailPassword" => (
            "PUT",
            "/api/v1/mail/password".into(),
            Some(json!({"password": "a made-up mail password"})),
        ),
        "getMailServer" => ("GET", "/api/v1/mail".into(), None),
        // No mail server is entered in the matrix, so the test e-mail is turned away for that.
        "sendTestEmail" => ("POST", "/api/v1/mail/test".into(), None),
        "getAiSetup" => ("GET", "/api/v1/ai".into(), None),
        // The matrix changes only what keeps AI off, so no actor can leave it on.
        "changeAiSetup" => (
            "PUT",
            "/api/v1/ai".into(),
            Some(json!({"model": "matrix-model"})),
        ),
        "setAiKey" => (
            "PUT",
            "/api/v1/ai/key".into(),
            Some(json!({"key": "a made-up ai key", "password": "not the password"})),
        ),
        "confirmAiAgreement" => (
            "POST",
            "/api/v1/ai/agreement".into(),
            Some(json!({"destination": "anthropic"})),
        ),
        "getWhatGoesWhere" => ("GET", "/api/v1/ai/what-goes-where".into(), None),
        "tryAiProvider" => ("POST", "/api/v1/ai/try".into(), None),
        "changeOrganizationSetting" => (
            "PUT",
            "/api/v1/settings/security.session-idle-minutes".into(),
            Some(json!({"value": 30})),
        ),
        "resetOrganizationSetting" => (
            "DELETE",
            "/api/v1/settings/security.session-idle-minutes".into(),
            None,
        ),
        "lockOrganizationSetting" => ("PUT", "/api/v1/settings/appearance.mode/lock".into(), None),
        "unlockOrganizationSetting" => (
            "DELETE",
            "/api/v1/settings/appearance.mode/lock".into(),
            None,
        ),
        "getSignUpPolicy" => ("GET", "/api/v1/auth/sign-up-policy".into(), None),
        "changeSignUpPolicy" => (
            "PUT",
            "/api/v1/auth/sign-up-policy".into(),
            Some(json!({"enabled": false, "domains": [], "version": 0})),
        ),
        // How many people with a role still have to set up a second step.
        "getSecondStepGap" => (
            "GET",
            format!("/api/v1/roles/{}/second-step-gap", fixture.a_role()?),
            None,
        ),
        _ => return Ok(server_request(operation)),
    }))
}

/// The server: its status, virus check, certificate and backups.
fn server_request(operation: &str) -> Option<Request> {
    Some(match operation {
        "getServerStatus" => ("GET", "/api/v1/admin/status".into(), None),
        // The matrix keeps the virus check off: switching it off while it is off changes nothing,
        // and *Check now* asks an address where nobody listens, which answers that it did not.
        "getVirusCheck" => ("GET", "/api/v1/admin/virus-check".into(), None),
        "changeVirusCheck" => (
            "PUT",
            "/api/v1/admin/virus-check".into(),
            Some(json!({"address": "", "version": 0})),
        ),
        "checkVirusScanner" => (
            "POST",
            "/api/v1/admin/virus-check/check-now".into(),
            Some(json!({"address": "127.0.0.1:1"})),
        ),
        "getOwnCertificate" => ("GET", "/api/v1/admin/certificate".into(), None),
        "downloadOwnCertificate" => ("GET", "/api/v1/admin/certificate/file".into(), None),
        "listBackups" => ("GET", "/api/v1/admin/backups".into(), None),
        "createBackup" => ("POST", "/api/v1/admin/backups".into(), None),
        // Already on in a new installation: it changes nothing, so everybody it lets through gets
        // the same answer.
        "changeBackupEncryption" => (
            "PUT",
            "/api/v1/admin/backups/encryption".into(),
            Some(json!({"encrypted": true, "version": 0})),
        ),
        _ => return None,
    })
}

/// The projects.
pub(super) fn project_request(
    fixture: &Fixture<'_>,
    operation: &str,
) -> Result<Option<Request>, Failure> {
    let target = fixture.project(Project::Target).to_string();
    let sibling = fixture.project(Project::Sibling).to_string();
    Ok(Some(match operation {
        // Projects.
        "listProjects" => ("GET", "/api/v1/projects".into(), None),
        "createProject" => (
            "POST",
            "/api/v1/projects".into(),
            Some(json!({"short_name": unique_short_name(fixture), "name": "Made by the matrix"})),
        ),
        "getOwnProjectPermissions" => (
            "GET",
            format!("/api/v1/me/project-permissions?projects={target},{sibling}"),
            None,
        ),
        "getProjectAi" => ("GET", format!("/api/v1/projects/{target}/ai"), None),
        "changeProjectAi" => (
            "PUT",
            format!("/api/v1/projects/{target}/ai"),
            Some(json!({"enabled": false})),
        ),
        "listProjectSettings" => ("GET", format!("/api/v1/projects/{target}/settings"), None),
        "changeProjectSetting" => (
            "PUT",
            format!("/api/v1/projects/{target}/settings/test.project-note"),
            Some(json!({"value": "short"})),
        ),
        "resetProjectSetting" => (
            "DELETE",
            format!("/api/v1/projects/{target}/settings/test.project-note"),
            None,
        ),
        "getProject" => ("GET", format!("/api/v1/projects/{target}"), None),
        "changeProject" => (
            "PATCH",
            format!("/api/v1/projects/{target}"),
            Some(json!({"version": 1, "name": "Renamed by the matrix"})),
        ),
        "createSubProject" => (
            "POST",
            format!("/api/v1/projects/{target}/sub-projects"),
            Some(json!({"short_name": unique_short_name(fixture), "name": "Made by the matrix"})),
        ),
        "previewProjectMove" => (
            "POST",
            format!("/api/v1/projects/{target}/move-preview"),
            Some(json!({"to": sibling})),
        ),
        "moveProject" => (
            "POST",
            format!("/api/v1/projects/{target}/move"),
            Some(json!({"to": sibling, "preview": "not a preview"})),
        ),
        // What roles see, and what a person can do and why: in the target project.
        "getFieldPermissions" => (
            "GET",
            format!("/api/v1/field-permissions?project={target}"),
            None,
        ),
        "changeFieldPermission" => (
            "PUT",
            format!(
                "/api/v1/field-permissions/{}/due-date?project={target}",
                fixture.a_role()?
            ),
            Some(json!({"level": "hidden"})),
        ),
        "getPeopleVisibility" => (
            "GET",
            format!("/api/v1/people-visibility?project={target}"),
            None,
        ),
        "changePeopleVisibility" => (
            "PUT",
            format!(
                "/api/v1/people-visibility/{}/followers?project={target}",
                fixture.a_role()?
            ),
            Some(json!({"level": "hidden"})),
        ),
        "checkAccess" => (
            "GET",
            format!(
                "/api/v1/check-access/people/{}?project={target}",
                fixture.a_person()
            ),
            None,
        ),
        "listPeopleToCheck" => (
            "GET",
            format!("/api/v1/check-access/people?project={target}"),
            None,
        ),
        _ => return Ok(None),
    }))
}

/// A person's agents (AI-30): the agents named here are nobody's, so a person who is let in is told
/// `resource.not-found`.
pub(super) fn agent_request(operation: &str) -> Option<Request> {
    let wrong = "not the password";
    Some(match operation {
        "listMyAgents" => ("GET", "/api/v1/agents".into(), None),
        "createAgent" => (
            "POST",
            "/api/v1/agents".into(),
            Some(json!({"name": "Made by the matrix"})),
        ),
        "createSeveralAgents" => (
            "POST",
            "/api/v1/agents/several".into(),
            Some(json!({"password": wrong, "agents": [{"name": "Made by the matrix"}]})),
        ),
        "createKeysOfAgents" => (
            "POST",
            "/api/v1/agents/keys".into(),
            Some(json!({"password": wrong, "agents": [{"agent": NOBODYS_RANDOM_ID}]})),
        ),
        "listAgentRequests" => ("GET", "/api/v1/agents/requests".into(), None),
        "approveAgentRequests" => (
            "POST",
            "/api/v1/agents/requests/approve".into(),
            Some(json!({"password": wrong, "requests": [NOBODYS_ORDERED_ID]})),
        ),
        "declineAgentRequest" => (
            "POST",
            format!("/api/v1/agents/requests/{NOBODYS_RANDOM_ID}/decline"),
            None,
        ),
        "getAgent" => ("GET", format!("/api/v1/agents/{NOBODYS_RANDOM_ID}"), None),
        "changeAgent" => (
            "PATCH",
            format!("/api/v1/agents/{NOBODYS_RANDOM_ID}"),
            Some(json!({"action": "stop", "version": 1})),
        ),
        "handAgent" => (
            "POST",
            format!("/api/v1/agents/{NOBODYS_RANDOM_ID}/hand-over"),
            Some(json!({"to": NOBODYS_RANDOM_ID, "version": 1})),
        ),
        "takeBackAgentOffer" => (
            "DELETE",
            format!("/api/v1/agents/{NOBODYS_RANDOM_ID}/hand-over"),
            None,
        ),
        "acceptAgent" => (
            "POST",
            format!("/api/v1/agents/{NOBODYS_RANDOM_ID}/accept"),
            None,
        ),
        "createAgentKey" => (
            "POST",
            format!("/api/v1/agents/{NOBODYS_RANDOM_ID}/keys"),
            Some(json!({"password": wrong, "name": "Made by the matrix"})),
        ),
        "renewAgentKey" => (
            "POST",
            format!("/api/v1/agents/{NOBODYS_RANDOM_ID}/keys/{NOBODYS_RANDOM_ID}/renew"),
            Some(json!({"password": wrong})),
        ),
        "deleteAgentKey" => (
            "DELETE",
            format!("/api/v1/agents/{NOBODYS_RANDOM_ID}/keys/{NOBODYS_RANDOM_ID}"),
            None,
        ),
        "stopAllMyAgents" => ("POST", "/api/v1/me/agents/stop-all".into(), None),
        "listMyAgentWork" => ("GET", "/api/v1/me/agents/work".into(), None),
        "listOrganizationAgents" => ("GET", "/api/v1/organization/agents".into(), None),
        "createOrganizationAgent" => (
            "POST",
            "/api/v1/organization/agents".into(),
            Some(organization_agent(&json!(null))),
        ),
        "changeOrganizationAgent" => (
            "PUT",
            format!("/api/v1/organization/agents/{NOBODYS_RANDOM_ID}"),
            Some(organization_agent(&json!(1))),
        ),
        _ => return None,
    })
}

/// What an agent of the organization shall be, with a role and a project that do not exist; on this
/// version when it is changed.
fn organization_agent(version: &Value) -> Value {
    json!({
        "name": "Made by the matrix",
        "purpose": "",
        "role": NOBODYS_ORDERED_ID,
        "projects": [NOBODYS_ORDERED_ID],
        "version": version,
    })
}
