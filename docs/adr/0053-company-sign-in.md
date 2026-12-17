# ADR-0053: Company sign-in: one provider, linked on purpose, groups that follow it

Status: **Accepted** · 2026-12-17 · refines AUTH-04 and [ADR-0025](0025-roles-groups-and-assignments.md); the answers to M12-Q2 to M12-Q4 of [the M12 plan](../milestones/M12/README.md)

## Context

AUTH-04 asks for sign-in through the account people already have at work (Entra ID, Google, Keycloak, Authentik and others that speak OpenID Connect), with the groups of the provider mapped to groups of Bugaboo. Groups carry roles (ADR-0025), so whoever decides who is in a group decides rights. Bugaboo has its own sign-in with passwords, passkeys and two-step codes, and no outside account can enter today.

Three mistakes are common in this place: an account taken over because two systems hold the same e-mail address, an organization locked out because its provider does not answer, and home-made code that checks a signature wrongly.

## Decision

1. **OpenID Connect, the authorization code with PKCE,** one provider for each installation. The settings are the address of the provider, the ID and the secret of Bugaboo there, and the name on the button; the rest is read from the provider's own description. The secret is a stored secret (SEC-16). Each sign-in has its own state, nonce and proof, works once and for ten minutes, and belongs to the browser that began it. Enforced by: SEC-SECRETS, ARCH-SETTINGS; the tests `auth_04_an_answer_for_another_browser_is_refused` and `auth_04_an_answer_works_once`.
2. **The library `openidconnect` checks the answer** of the provider: signature, issuer, audience, times and nonce. Only algorithms with a public key are accepted. It brings `rsa` 0.9 with the advisory RUSTSEC-2023-0071, which the maintainer accepted for this use on 2026-12-17: Bugaboo checks signatures with it and holds no private RSA key. The calls to the provider go through the client Bugaboo has (`ureq`), over HTTPS only, with limits of time and size and without following a redirect. Enforced by: DEP-SBOM, DEP-LICENSES; the tests `auth_04_a_token_signed_with_a_shared_key_is_refused` and `auth_04_a_wrong_issuer_audience_nonce_or_time_is_refused`.
3. **A person is known by the provider's own ID of them** (issuer and subject), never by their e-mail address. An account that exists is linked when its person, signed in the old way, chooses *Link my company account*, or when a person accepts an invitation with their company account. An equal address alone links nothing and gives a page that says how to link. Enforced by: the tests `auth_04_an_equal_e_mail_address_links_no_account` and `auth_04_one_company_account_is_linked_to_one_person`.
4. ***Let new people in*** is off at the start: somebody without an account or an invitation is refused. When it is on, a new person gets an account with the name and the address the provider gives, the paired groups, and nothing else. Enforced by: ARCH-SETTINGS; the test `auth_04_a_new_person_gets_only_the_paired_groups`.
5. **Paired groups follow the provider.** An administrator pairs a group of the provider (by its ID or name as the provider sends it) with a group of Bugaboo. At every company sign-in the membership of the person in paired groups becomes what the provider says; a paired group cannot be changed by hand, and Bugaboo says why. Each change is in the security log. When the provider sends no list of groups (some send only a link when there are many), nothing is changed and the administrators are told. Pairing a group that holds, anywhere, a role with a permission of kind *Manage* over people, groups, roles or settings asks for a second look and the administrator's password. Enforced by: ARCH-PERMS, ARCH-EVENTS; the tests `auth_04_paired_groups_become_what_the_provider_says` and `auth_04_a_missing_list_of_groups_changes_nothing`.
6. **The last door stays open.** A change by the provider never takes the last administrator away (ADR-0025, decision 6). *Company account only* takes passwords and passkeys from everybody but administrators, can be switched on only by an administrator whose session began with a company account, and is switched off on the command line when nobody gets in. Enforced by: the tests `auth_04_the_provider_cannot_remove_the_last_administrator` and `auth_04_an_administrator_signs_in_while_the_provider_is_silent`.
7. **The second step.** A rule that asks for a second step (ADR-0025, decision 7) counts after a company sign-in too, unless the administrator says that the provider asks for it (*The company sign-in has a second step*); that choice is in the security log. Enforced by: ARCH-SETTINGS; the test `auth_04_a_role_with_two_step_sign_in_asks_after_a_company_sign_in`.
8. **Sessions end sooner.** A session that began with a company account ends after the setting `security.company-session-hours`, 12 at the start and never more than the organization's longest session, so a person who left the company loses the way in within that time. *Switch off* ends everything at once, as today. Access keys and grants of apps are not ended by the provider; they run out, and *Switch off* ends them. Enforced by: ARCH-SETTINGS; the test `auth_04_a_company_session_ends_after_its_hours`.
9. **What is stored:** for each linked person the issuer, the subject, when it was linked and last used. Tokens of the provider are not kept after the sign-in. Enforced by: DATA-MARKS, DATA-LOGS.

## Consequences

- Bugaboo calls one more outside address, only after an administrator entered it. Without it nothing changes.
- Taking a person out at the provider does not end their session at once. The hours of decision 8 are the price, and the page of the settings says so.
- The tests need a provider of their own: a small fake one inside the test programs, never a real service.

## Alternatives considered

- **Linking by a verified e-mail address:** easy for everybody, and whoever can choose an address at the provider takes over an account. Rejected.
- **Everybody the provider lets in, from the start** (M12-Q2, option a): in a large company that is thousands of people. Offered as a switch.
- **Our own code over a library for signed tokens:** fewer packages, and the checks that matter would be ours to forget. Rejected.
- **SAML, and accounts made and removed by the provider on its own (SCIM):** not in M12 (M12-Q16).
- **Several providers at once:** not in M12; the stored link names its issuer, so they can come later.

## Enforced by

SEC-MATRIX, SEC-SECRETS, ARCH-SETTINGS, ARCH-PERMS, ARCH-EVENTS, DATA-MARKS, DATA-LOGS, DEP-SBOM, DEP-LICENSES; review (no second place checks a token of the provider).
