# WP-05 — Company sign-in on the server

**Wave 1 · Folder / branch:** `bugaboo.win3` / `WIN3` · **Model:** Opus (sign-in)
**Features:** AUTH-04 (owner). ADR-0053; ADR-0044, amendment 2026-12-17; the answers M12-Q2 to Q4.

## Goal

People sign in with their company account, their groups come with them, and nobody is locked out or takes over an account.

## Where

- **Owns:** a new module of `bb-auth` for the checks (no I/O), a port of `bb-app` for the calls to the provider with its adapter in the server, the use cases in `crates/bb-app/src/auth/`, migration **86** (links, paired groups, sign-ins begun), the routes, the settings, the command that switches *Company account only* off.
- **Shared files, one entry each:** as WP-04, and `crates/bb-core/src/settings/`.
- **Does not touch:** the screens (WP-13), the OAuth server for AI apps.

## What is decided

ADR-0053 is the decision; what it leaves to this package:

- **The library.** `openidconnect` without its own client for the network; the calls go through `ureq` behind the port. Check its weight and its duplicates first (DEP-REGISTER, DEP-LICENSES, DEP-SBOM, SEC-ADVISORIES). The accepted advisory is RUSTSEC-2023-0071 and no other: a second one stops the package. Its reason in `deny.toml` and the register names this use and both versions of `rsa` (0.9 here, 0.10 through `webauthn-rs`).
- **The session.** The way a session is opened, its cookies and its second step are the ones that exist (`session_open.rs`, `session.rs`, `cookies.rs`); a company sign-in is one more way to the same place. What differs is when the second step is asked (ADR-0053, decision 7).
- **Confirming a person.** The fresh company sign-in joins `confirm_password` in one helper, and every caller of it gets the new way (decision 10, M9-F200).
- **The rule of outside addresses** moves here from the AI part to a place that this package, the AI provider and later the webhooks use (ADR-0055, decision 5).
- **The way back.** The provider sends the browser back with a plain GET from another site, so the cookie that ties the sign-in to the browser is `SameSite=Lax`, `__Host-`, in the one table of cookies, and lives ten minutes.
- **The page after a refusal** says the same for an address that has an account here and one that has none.
- **Limits:** sign-ins begun count per network like failed tries; what the provider sends is read to a named most of bytes and groups.
- **A fake provider** for the tests, in the test programs only: it signs with a key made for the test and can be told to lie in each way that a test needs.

## Tasks

1. The acceptance tests and the fake provider.
2. The library and its register entry, the checks, the port and its adapter.
3. Begin, way back, link, unlink, invitation, *Let new people in*.
4. Confirming without a password, in the one helper. Paired groups, *Company account only*, the second step, the hours of a session.
5. *Switch off*, *Remove a person*, *Download my data*.

## Acceptance tests (write first)

Those that ADR-0053 and the amendment of ADR-0044 name, on both databases, and `auth_04_the_page_after_an_unknown_account_tells_nothing`, `auth_04_a_redirect_of_the_provider_is_not_followed`, `auth_04_a_huge_answer_of_the_provider_is_cut_off`.

## Checks

SEC-MATRIX, SEC-COOKIES, SEC-SECRETS, SEC-ADVISORIES, ARCH-SETTINGS, ARCH-PERMS, ARCH-EVENTS, ARCH-DB-PARITY, DATA-MIGRATIONS, DATA-MARKS, DATA-LOGS, DEP-REGISTER, DEP-LICENSES, DEP-SBOM.

## Docs to update

Architecture §7 (*Sign-in and sessions*) and §12 (the proofs); ADR-0053 where the build made it more exact; a guide for administrators with the steps for the four providers named in AUTH-04, marked as not tried with the real service.

## Review

Code review with the SSOT/DRY/ODR gate, and a security review that tries each way to take over an account.

## Personal data

The link (provider, its ID of the person, when linked and last used).

## Depends on

WP-01.
