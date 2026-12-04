# WP-01 — The small fixes of 2026-12-04

**Wave 0 · Folder / branch:** `bugaboo.win2` / `WIN2` · **Model:** Sonnet (four fixes with their files and tests named; no decision left open)
**Features:** AUTH-01 (a new password typed twice), AUTH-06 (accepting an invitation), AUTH-09 (the setup code), THM-02 and CFG-04 (the theme of a new account), UX-01 (nothing moves under the cursor). Follow-ups M10-F216, F218, F219, F220, asked for by the maintainer on 2026-12-04. Independent of the documents: it starts at once and needs no answer of M11.

## Goal

Four things the maintainer met on the first start of 0.6.1 are put right. Every form that sets a new password asks for it twice. The setup-code hint no longer sends a person who started Bugaboo in a window looking for a file that exists only for a service. The theme picked before the first sign-in is the theme of the new account. The window *New issue* keeps its height while the project is typed.

## Where

- **Owns:** `web/app/src/shared/fields.tsx` (the new-password field and its second field), `web/app/src/features/setup/AccountStep.tsx`, `web/app/src/features/setup/CodeStep.tsx`, `web/app/src/features/invitation/AcceptForm.tsx`, `web/app/src/features/account/PasswordSection.tsx`, `web/app/src/features/account/ConfirmPasswordField.tsx` and `web/app/src/features/agents/PasswordAgain.tsx` (made one, see below), the forms that use them, `web/app/src/features/shell/ThemeBar.tsx` and what sends the theme with a new account, `web/app/src/features/issues/NewIssueDialog.tsx` and `NewIssueForm.tsx`, the keys of `messages/en.json` these need, the user docs of signing in and of the first start (`userDocs/`), and the tests below.
- **Server, only if needed:** the requests that make an account (the first administrator, accepting an invitation, which signing up also uses) take the person's starting appearance as an optional member (an addition to API v1, nothing tightened), written into the person's settings in the same change that makes the account (`crates/bb-app/src/auth/account.rs`, `invitations.rs`).
- **Does not touch:** documents, the password rules of the server (AUTH-01 stays as it is), the setup page's steps other than the hint.

## What is decided

- **One field *Password again*** (M10-F216). The new-password field of `shared/fields.tsx` (`NewPasswordField`) gains its second box, *Password again*, in the same component, so every form that sets a new password gets both from one place: the first administrator, accepting an invitation (and so signing up, which ends on the same form), and *Change password* under *Sign-in and security*, which today writes its own field and moves to the shared one. While the two differ the second box says "The two passwords are not the same." under it (shown once the second box has lost the focus or the form is sent, never on each key), and the form is not sent; the server is not asked. Both boxes take `autoComplete.newPassword`. The words are message keys; *Password again* is proposed for the glossary by WP-02 (*Don't say*: confirm password, repeat password).
- **One field for the current password.** `account/ConfirmPasswordField.tsx` and `agents/PasswordAgain.tsx` are two components for the same thing (the person's own password, asked again before something that could lock them out), one with a failure line. They become one shared field with an optional failure, under a name that says what it asks (for example `CurrentPasswordField`), so that *Password again* means only the second box of a new password. The label stays *Your password*. This is the SSOT/DRY/ODR gate on the code this package touches.
- **The hint on the setup code** (M10-F218). `first-run.code.where` says first where the code is for a person who started Bugaboo in a window, then that the file `setup-code.txt` exists only when Bugaboo runs as a service: "Look in the window where Bugaboo is running for the line that starts with *Setup is open*. Only when Bugaboo runs as a service is the code saved in a file instead, `setup-code.txt` in its data folder." The `README.txt` of the zips already says so (done 2026-12-04); the two say the same.
- **The theme before the first sign-in** (M10-F219). The choice of the theme bar (`ThemeBar.tsx`, kept in the browser before anybody signs in) is sent with the request that makes the account and becomes the new person's appearance (`appearance.theme`, and the light or dark theme it names), for the first administrator, for an invitation and for signing up. A choice of *Match my device* stays *Match my device*. Nothing is sent when the person never touched the bar: the account starts with the defaults, as today. After the first sign-in the account's appearance applies, as before.
- **The height of *New issue*** (M10-F220). The window holds its height while the field *Project* is typed: the list of suggestions opens over the window (a popover, as every other combo box), the fields that depend on the project keep their room until a project is chosen, and the window grows only when the chosen project's form has more fields, once. Measured with `expectStill` on the window's box while the project is typed letter by letter, on a computer and a phone.

## Tasks

1. Write the acceptance tests below.
2. *Password again* in the shared field; the three forms on it; one current-password field.
3. The hint's words.
4. The theme with a new account (browser, and the optional member on the server if the account is made there).
5. *New issue* without movement.
6. User docs; screenshots of the changed screens in the four themes, computer and phone, looked at against UX design §1.1 before the push.

## Acceptance tests (write first)

- `web/app/src/shared/fields.test.tsx`: `auth_01 a new password is asked twice and the form waits until both match` (no request while they differ; the message once the second box is left; sent when they match).
- e2e `auth_01 every form that sets a new password asks for it again` (setup, invitation, *Change password*; computer and phone).
- A component test that the current-password field shows the failure line only when given one (the one field of the account pages and of the agents' forms).
- e2e `auth_09 the setup page says the code file exists only for a service` (the text of `first-run.code.where`).
- `crates/bb-server` (both databases), if the server takes the member: `thm_02_a_new_account_starts_with_the_theme_chosen_before_sign_in` for the first administrator, an invitation and signing up; `thm_02_an_account_made_without_a_choice_starts_with_the_defaults`.
- e2e `thm_02 the theme chosen before the first sign-in carries over` (pick *Dusk* on the setup page, make the first administrator, the signed-in page is *Dusk*; the same for an invitation).
- e2e `ux_01 the window New issue keeps its height while the project is typed` (`expectStill` on the window, computer and phone).

## Checks

`cargo xtask check staged`, TXT-LITERAL, TXT-TERMS, THEME-ONLY, TEST-A11Y, LINT-DRY, ARCH-API-FREEZE (an optional member only), SEC-MATRIX (no new route), the e2e tests of the touched screens.

## Docs to update

User docs: signing in and the first start (the password twice, where the setup code is, the theme carried over). The glossary entry *Password again* is proposed in WP-02; until it lands, the builder uses the key and the words above.

## Review

Code review with the SSOT/DRY/ODR gate: one new-password field and one current-password field, no copy per form; the theme sent from the one source of the appearance (`useAppearance`), not read twice. A UX review of the pictures (the forms with the second box and its message, *New issue* while the project is typed). Security review is not needed: the server's password rules do not change, and the second box is checked only in the browser.

## Personal data

None new: the theme is a setting of the person, already marked.

## Depends on

Nothing. Starts at once, beside WP-02.
