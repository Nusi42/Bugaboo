//! The words of the API description that more than one program needs, each written once: the marks
//! that `bb-api` puts on a route, the words of a paged list, the four words for a route that needs no single
//! permission of the catalogue, and the names of the actors and answers of the permission matrix (SEC-MATRIX).
//! `sec_matrix::RECORD_PATH` is the exception that is no word of the API: the path of the record in
//! the repository.
//!
//! The crate has no dependencies and does no work, so `bb-api` (which writes the words), the server
//! tests (which read them) and `xtask` (whose checks read the generated description) can all
//! import it without pulling in the server (coding-standards §1, one definition).

#![forbid(unsafe_code)]

/// The marks `bb-api` writes into the API description, from the route table (`bb-api`
/// `permissions::ROUTES`). No handler writes one by hand.
pub mod marks {
    /// What a route needs: a key of the permission catalogue, or one of the words in
    /// [`crate::needs`].
    pub const PERMISSION: &str = "x-permission";
    /// A route whose answer holds personal data: never stored by a browser or a cache.
    pub const NEVER_STORED: &str = "x-never-stored";
    /// A route whose answer hands out a secret: never stored, never compressed.
    pub const SECRET: &str = "x-secret";
    /// A route that saves long text: it takes the token of the edit lock besides the version
    /// (ADR-0019). Written from the list of such routes in `bb-api`.
    pub const LONG_TEXT: &str = "x-long-text";
    /// A string property of an answer that holds HTML the server rendered with `bb-markdown`
    /// (a description, a comment). The generated client turns it into a `SafeHtml` through
    /// `markSafeHtml`; no other string is ever one (SEC-RICHTEXT). Written from the table
    /// `SAFE_HTML_PROPERTIES` in `bb-api`.
    pub const SAFE_HTML: &str = "x-safe-html";
    /// The schema of the ID of a person (`UserId`): whatever references it takes or names a person,
    /// never the account of an agent of the organization (ADR-0029, amendment 2026-12-17). Written
    /// on the one schema, so the routes that take a person are read from the description.
    pub const PERSON: &str = "x-person";
    /// The schema of the values of own fields (`OwnValues`): a request that sets them may name a
    /// person in an own field of a person or of people. Written on the one schema, like `x-person`.
    pub const OWN_VALUES: &str = "x-own-values";
}

/// The words of a change that does not overwrite another one unseen (ADR-0019 amendment M3): the
/// properties of the request body that ARCH-VERSIONED looks for, and the schema of the answer to a
/// stale version.
pub mod versions {
    /// The version the person read, in the body of every change.
    pub const VERSION: &str = "version";
    /// The token of the edit lock, in the body of every save of long text.
    pub const LOCK_TOKEN: &str = "lock_token";
    /// The properties of a request body that hold the long text of a record (a description, the
    /// text of a comment). A change of an existing record (a body with a `version`) that holds one
    /// is refused by ARCH-VERSIONED unless the route is marked `x-long-text`, so no change writes
    /// long text without the edit lock (M3-F50). Making a new record has no version and no lock.
    pub const LONG_TEXT_PROPERTIES: &[&str] = &["description", "text"];
    /// The schema of the `409` answer to a stale version.
    pub const CONFLICT_SCHEMA: &str = "ConflictProblem";
}

/// The words of a paged list: the query parameters a list route takes, and the properties of its
/// answer (PERF-02). `bb-api` writes them, ARCH-LEAN holds the generated description to them.
pub mod paging {
    /// The query parameter that says which fields an answer holds.
    pub const FIELDS: &str = "fields";
    /// The query parameter that says where a page starts.
    pub const CURSOR: &str = "cursor";
    /// The query parameter that says how long a page is; it has a maximum.
    pub const LIMIT: &str = "limit";
    /// The query parameter that asks for related objects inside the items.
    pub const INCLUDE: &str = "include";
    /// The property of an answer that holds the list; the only name of a list that is paged.
    pub const ITEMS: &str = "items";
    /// The property of a page that holds the position of the next page (`null` on the last page).
    pub const NEXT_CURSOR: &str = "next_cursor";
    /// The property of the answer of a list with a hard cap that says the cap cut it off.
    pub const TRUNCATED: &str = "truncated";
}

/// The words for a route that needs no permission of the catalogue.
pub mod needs {
    /// Anybody, also nobody signed in.
    pub const PUBLIC: &str = "public";
    /// A signed-in person, nothing more.
    pub const SIGNED_IN: &str = "signed-in";
    /// A person's own sign-in data: password, passkeys, second step, sessions.
    pub const OWN_ACCOUNT: &str = "own-account";
    /// A permission that depends on the record the request names: its kind decides what a person
    /// needs to change it (a project, an issue), so the route lets in whoever is signed in and the
    /// use case judges the record (ADR-0019, edit locks and drafts).
    pub const BY_RECORD: &str = "by-record";
    /// All four, for the code that checks a declaration is a key or one of these.
    pub const WITHOUT_CATALOGUE: [&str; 4] = [PUBLIC, SIGNED_IN, OWN_ACCOUNT, BY_RECORD];
}

/// The names the permission matrix (SEC-MATRIX) writes into its record.
pub mod sec_matrix {
    /// The record of what the matrix covered. A path in the repository (from its root), not a word of
    /// the API.
    pub const RECORD_PATH: &str = "tools/checks/sec-matrix-record.txt";

    /// The environment variable that makes the matrix test write the record instead of comparing
    /// with it, and the value it needs.
    pub const WRITE_VARIABLE: &str = "BB_SEC_MATRIX_RECORD";
    /// The value of [`WRITE_VARIABLE`] that writes.
    pub const WRITE_VALUE: &str = "write";

    /// The start of the name of the test that runs the matrix.
    const MATRIX_TEST: &str = "sec_01_every_route";

    /// The command that writes the record again, after a route or an actor is added.
    #[must_use]
    pub fn write_command() -> String {
        format!(
            "{WRITE_VARIABLE}={WRITE_VALUE} cargo xtask db run -- cargo test -p bb-server {MATRIX_TEST}"
        )
    }

    /// The way into the product that the matrix runs a route through. The first column of a line of
    /// the record: the API is the only one today; e-mail, search, the assistant and exports add
    /// theirs with their milestones (M2-F65).
    pub const ENTRY_API: &str = "api";
    /// The list of notifications a person is shown in the app: what the server tells them on its
    /// own, shaped for them when they ask (NTF-01, SEC-06).
    pub const ENTRY_NOTIFICATIONS: &str = "notifications";
    /// The e-mail the server sends to a person on its own, shaped for them when it is sent
    /// (NTF-02, SEC-06).
    pub const ENTRY_MAIL: &str = "e-mail";
    /// The e-mail of an e-mailed search, which the server sends to its person on its own at the
    /// hour they chose, run with their rights when it is sent (QRY-07).
    pub const ENTRY_SEARCH_MAIL: &str = "search-mail";
    /// The tools of the one registry as an AI app or an agent calls them at `/mcp` (AI-21, AI-36):
    /// every tool has a `tool` line in the record, answered for every actor of [`mcp_actors`].
    pub const ENTRY_MCP: &str = "mcp";
    /// The assistant of the panel (AI-10, AI-05): for every starting role as the person who asks, an
    /// `ask` line says what the fake provider was given and what the assistant could propose and apply.
    pub const ENTRY_ASSISTANT: &str = "assistant";
    /// A line of the record that starts like this is an `assistant` row.
    pub const ASK_LINE: &str = "ask ";
    /// The file of *Download my data* a person makes of themselves (PRIV-03, M2-F65) is an entry
    /// point of its own: a line of the record that starts like this is an `export` row, one for every
    /// starting role and every kind of record in that person's file, saying what of the masked
    /// fields and of other people was in it.
    pub const EXPORT_LINE: &str = "export ";
    /// The relation map (ISS-16, PRIV-13) is an entry point of its own: a line of the record that
    /// starts like this is a `map` row, one for every starting role and each kind of map
    /// ([`MAP_KINDS`]), saying whether the map showed an issue the reader may not see
    /// (`hidden=`) and, for the map of an issue, one joined to the start only through it
    /// (`behind=`), each [`ABSENT`] or [`PRESENT`].
    pub const MAP_LINE: &str = "map ";
    /// The map of one issue, walked from it.
    pub const MAP_OF_ISSUE: &str = "issue";
    /// The map of the results of a search.
    pub const MAP_OF_SEARCH: &str = "search";
    /// Every kind of map the matrix reads.
    pub const MAP_KINDS: [&str; 2] = [MAP_OF_ISSUE, MAP_OF_SEARCH];
    /// The documents of a restricted folder (DOC-03, PRIV-13) are an entry point of their own: a
    /// line of the record that starts like this is a `restricted` row, one for every route of
    /// documents, saying what it answered a [`RESTRICTED_MEMBER`] and a [`RESTRICTED_OUTSIDER`] of
    /// the folder's group, who otherwise hold the same role.
    pub const RESTRICTED_LINE: &str = "restricted ";
    /// A project lead in the group of the restricted folder.
    pub const RESTRICTED_MEMBER: &str = "member";
    /// A project lead in no group of the restricted folder.
    pub const RESTRICTED_OUTSIDER: &str = "outsider";
    /// The key of an agent of the member with a running attempt in the project: it reads the
    /// documents the member sees, as AI, and changes none on the routes (ADR-0029, amendment M11).
    pub const RESTRICTED_AGENT: &str = "agent";
    /// Whether a route of the API description is one of the documents of a project: below
    /// `/projects/{project}/documents`, or the finish of an upload and the download of a file of
    /// the documents.
    #[must_use]
    pub fn is_document_route(path: &str) -> bool {
        path.contains("/projects/{project}/documents") || path.contains("/document-")
    }
    /// What AI is given of documents (DOC-09, AI-03) is an entry point of its own: a line of the
    /// record that starts like this is an `ai-document` row, one for every starting role through
    /// the assistant ([`ENTRY_ASSISTANT`]) and through an app ([`ENTRY_MCP`]), saying what
    /// `get_document` answered for a page the person sees ([`AI_DOCUMENT_OPEN`]), a page in a
    /// restricted folder kept from AI that the person sees in the app ([`AI_DOCUMENT_KEPT`]), and a
    /// page in a restricted folder the person is not let into ([`AI_DOCUMENT_HIDDEN`]).
    pub const AI_DOCUMENT_LINE: &str = "ai-document ";
    /// A page of the project with no restriction.
    pub const AI_DOCUMENT_OPEN: &str = "open";
    /// A page in a restricted folder kept from AI, whose group the person is in.
    pub const AI_DOCUMENT_KEPT: &str = "kept";
    /// A page in a restricted folder whose group the person is not in.
    pub const AI_DOCUMENT_HIDDEN: &str = "hidden";
    /// What `search_documents` named of the kept and the hidden page: [`PRESENT`] when it named one,
    /// [`ABSENT`] when it found the open page and named neither, else its refusal, or [`NOTHING`]
    /// when it found nothing at all.
    pub const AI_DOCUMENT_SEARCH: &str = "search";
    /// A search of an `ai-document` line that found nothing at all.
    pub const NOTHING: &str = "nothing";
    /// What `create_page` answered for a page in the restricted folder kept from AI.
    pub const AI_DOCUMENT_CREATE: &str = "create";
    /// The entry points of the `ai-document` rows.
    pub const AI_DOCUMENT_ENTRIES: [&str; 2] = [ENTRY_ASSISTANT, ENTRY_MCP];
    /// A `map` line says that nothing of an issue was on the map.
    pub const ABSENT: &str = "absent";
    /// See [`ABSENT`].
    pub const PRESENT: &str = "present";
    /// An `export` line says `estimate=` or `status=` [`NOT_IN_KIND`] for a kind of record that has
    /// no such field, and `others=` [`NOT_IN_KIND`] for one that names nobody else.
    pub const NOT_IN_KIND: &str = "none";
    /// An `ask` line says `kept=` [`HELD_BACK`] or [`SENT`]: whether anything that is *Never sent to
    /// AI* was in a request to the provider.
    pub const HELD_BACK: &str = "held-back";
    /// See [`HELD_BACK`].
    pub const SENT: &str = "sent";
    /// An `ask` line says `apply=` [`NO_PROPOSAL`] when the assistant made no proposal to apply.
    pub const NO_PROPOSAL: &str = "none";
    /// An `ask` line says `forged=` [`INVALID_PROPOSAL`] when *Apply* turned away a reference that
    /// this server never made for the person (`ai.proposal-invalid`).
    pub const INVALID_PROPOSAL: &str = "proposal-invalid";
    /// What an `ask` line may say for `forged=`: the answers that turn away a reference nobody made.
    pub const FORGED_REFUSALS: [&str; 3] = [FORBIDDEN, NOT_FOUND, INVALID_PROPOSAL];
    /// Every entry point the record may name for a route of the API or a tool. The assistant has
    /// lines of its own ([`ENTRY_ASSISTANT`]), which name no route.
    pub const ENTRY_POINTS: [&str; 2] = [ENTRY_API, ENTRY_MCP];
    /// A line of the record that starts like this is a tool; the others are routes and deliveries.
    pub const TOOL_LINE: &str = "tool ";
    /// A line of the record that starts like this is a member of the body of a route that has a
    /// rule of its own beside the other members (the switches of an agent): the route, the member,
    /// and what every actor of that line was answered.
    pub const MEMBER_LINE: &str = "member ";
    /// The person an agent works for, changing it with their session.
    pub const THE_AGENTS_PERSON: &str = "the-agents-person";
    /// An access key of the person an agent works for, one that may see and change.
    pub const KEY_OF_THE_AGENTS_PERSON: &str = "key-of-the-agents-person";
    /// The key of an agent that was handed an issue (nothing ticked) and has not taken it: it
    /// reaches only that issue, and writes there only after it took it.
    pub const AGENT_WITH_WORK: &str = "agent-with-work";
    /// The key of an agent that was handed an issue and took it, so an attempt of it runs.
    pub const AGENT_WITH_AN_ATTEMPT: &str = "agent-with-an-attempt";
    /// The key of an agent that was handed an issue, and calls a tool about another one.
    pub const AGENT_ON_ANOTHER_ISSUE: &str = "agent-on-another-issue";
    /// The key of an agent under a standing rule that found the issue: it proposes and nothing else.
    pub const AGENT_UNDER_A_RULE: &str = "agent-under-a-rule";
    /// The key of an agent handed an issue of a project where AI was switched off afterwards.
    pub const AGENT_IN_AN_AI_OFF_PROJECT: &str = "agent-in-an-ai-off-project";
    /// A person who signed in through an AI app with the scope to change.
    pub const PERSON_VIA_APP: &str = "person-via-app";
    /// Every actor that is an agent starts like this.
    pub const AGENT_PREFIX: &str = "agent";
    /// A `tool` line says that the tool changes something.
    pub const EFFECT_CHANGES: &str = "changes";
    /// A `tool` line says whom the tool is for: agents only.
    pub const AUDIENCE_AGENTS: &str = "agents";
    /// A `tool` line says whom the tool is for: people only (their own time).
    pub const AUDIENCE_PEOPLE: &str = "people";
    /// A `tool` line says whom the tool is for: programs only (a person's key or an app's grant).
    pub const AUDIENCE_PROGRAMS: &str = "programs";
    /// A `tool` line says whom the tool is for: everyone.
    pub const AUDIENCE_EVERYONE: &str = "everyone";

    /// Whom a tool is for, in the words of the record.
    #[must_use]
    pub const fn audience_of(
        for_agents: bool,
        for_people: bool,
        for_programs: bool,
    ) -> &'static str {
        if for_agents {
            AUDIENCE_AGENTS
        } else if for_people {
            AUDIENCE_PEOPLE
        } else if for_programs {
            AUDIENCE_PROGRAMS
        } else {
            AUDIENCE_EVERYONE
        }
    }
    /// The actors every `tool` line names: nobody, a person with each starting role (who calls with
    /// a key that may do all they may), a person signed in through an app, and seven kinds of
    /// agent.
    #[must_use]
    pub fn mcp_actors(role_keys: &[&str]) -> Vec<String> {
        let mut actors = vec![NOBODY.to_owned()];
        actors.extend(role_keys.iter().map(|key| role_actor(key)));
        actors.extend(
            [
                PERSON_VIA_APP,
                AGENT_WITHOUT_WORK,
                AGENT_WITH_WORK,
                AGENT_WITH_AN_ATTEMPT,
                AGENT_ON_ANOTHER_ISSUE,
                AGENT_UNDER_A_RULE,
                AGENT_IN_AN_AI_OFF_PROJECT,
                AGENT_OF_THE_ORGANIZATION,
            ]
            .map(str::to_owned),
        );
        actors
    }
    /// A `delivery` line says `heard=` [`YES`] or [`NO`]: whether anything reached the recipient.
    pub const YES: &str = "yes";
    /// See [`YES`].
    pub const NO: &str = "no";
    /// A `delivery` line says `status=` [`SHOWN`] or [`LEFT_OUT`]: whether the changed field was in
    /// what the recipient was told.
    pub const SHOWN: &str = "shown";
    /// See [`SHOWN`].
    pub const LEFT_OUT: &str = "hidden";
    /// Every entry point the record may name for what the server sends on its own: each has a
    /// `delivery` line for every starting role as the recipient.
    pub const DELIVERY_POINTS: [&str; 3] = [ENTRY_NOTIFICATIONS, ENTRY_MAIL, ENTRY_SEARCH_MAIL];

    /// Nobody is signed in.
    pub const NOBODY: &str = "nobody";
    /// A person without a role.
    pub const NO_ROLE: &str = "no-role";
    /// Each starting role is an actor named `role-` and the key of the role
    /// (`bb_policy::StartingRole::code`); [`role_actor`] makes the name.
    const ROLE_PREFIX: &str = "role-";
    /// A role on the parent project.
    pub const LEAD_ON_PARENT: &str = "lead-on-parent";
    /// A role on a sibling project only.
    pub const LEAD_ON_SIBLING_ONLY: &str = "lead-on-sibling-only";
    /// *No access* on the project.
    pub const NO_ACCESS_ON_TARGET: &str = "no-access-on-target";
    /// *No access* on the project, under a lead.
    pub const NO_ACCESS_UNDER_LEAD: &str = "no-access-under-lead";
    /// The person who holds exactly the permission the route declares.
    pub const EXACTLY_THE_PERMISSION: &str = "exactly-the-permission";
    /// The access key that may only see.
    pub const KEY_SEE_ONLY: &str = "key-see-only";
    /// The access key for another project.
    pub const KEY_FOR_ANOTHER_PROJECT: &str = "key-for-another-project";
    /// The key of an agent that has no work: it reads only its own record (AI-30).
    pub const AGENT_WITHOUT_WORK: &str = "agent-without-work";

    /// The key of an agent of the organization with the role of an administrator in the project,
    /// and no work and no person: it does what its role allows, less what no agent holds (AUTH-08).
    pub const AGENT_OF_THE_ORGANIZATION: &str = "agent-of-the-organization";

    /// The actor that holds the starting role with this key.
    #[must_use]
    pub fn role_actor(key: &str) -> String {
        format!("{ROLE_PREFIX}{key}")
    }

    /// The actors every record has besides the ones that hold a starting role.
    pub const FIXED_ACTORS: [&str; 7] = [
        NOBODY,
        NO_ROLE,
        LEAD_ON_PARENT,
        LEAD_ON_SIBLING_ONLY,
        NO_ACCESS_ON_TARGET,
        NO_ACCESS_UNDER_LEAD,
        EXACTLY_THE_PERMISSION,
    ];
    /// The actors with an access key, wanted once the description has a route that makes a key.
    pub const KEY_ACTORS: [&str; 2] = [KEY_SEE_ONLY, KEY_FOR_ANOTHER_PROJECT];

    /// The request is let in.
    pub const ALLOWED: &str = "allowed";
    /// Nobody is signed in.
    pub const NOT_SIGNED_IN: &str = "not-signed-in";
    /// The actor knows the place and lacks the permission.
    pub const FORBIDDEN: &str = "forbidden";
    /// The actor may not know about the project.
    pub const NOT_FOUND: &str = "not-found";
    /// An access key at a route of the owner's own sign-in data.
    pub const NOT_FOR_KEYS: &str = "not-for-keys";
    /// A request the server could not take as it was sent (`request.invalid`): never an answer the
    /// record holds, only what a failure of the matrix names (M10-F206).
    pub const INVALID: &str = "invalid";
    /// What an answer is called in the record.
    pub const ANSWERS: [&str; 5] = [ALLOWED, NOT_SIGNED_IN, FORBIDDEN, NOT_FOUND, NOT_FOR_KEYS];
}

/// The name of the one Trusted Types policy of the browser app (SEC-13, ADR-0011), written once.
/// It is a macro so that `concat!` can put it into the content security policy of `bb-api`;
/// [`trusted_types::POLICY`] is the same text as a constant. `cargo xtask gen api` writes it to the
/// browser client (`browser.generated.ts`), where the policy is made.
#[macro_export]
macro_rules! trusted_types_policy {
    () => {
        "bugaboo-markdown"
    };
}

/// Where the server serves the style sheets of own themes (ADR-0026, update M8): every address of
/// one starts with this. `cargo xtask gen api` writes it to the browser client
/// (`browser.generated.ts`), which keeps only such an address in the copy for the first frame.
pub const OWN_THEME_SHEETS: &str = "/themes/";

/// The Trusted Types policy of the browser app.
pub mod trusted_types {
    /// The name of the policy: the only one the content security policy lets make HTML.
    pub const POLICY: &str = trusted_types_policy!();
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn every_name_of_the_matrix_is_there_once() {
        let actors: BTreeSet<&str> = sec_matrix::FIXED_ACTORS
            .iter()
            .chain(&sec_matrix::KEY_ACTORS)
            .copied()
            .collect();
        assert_eq!(
            actors.len(),
            sec_matrix::FIXED_ACTORS.len() + sec_matrix::KEY_ACTORS.len()
        );
        let answers: BTreeSet<&str> = sec_matrix::ANSWERS.iter().copied().collect();
        assert_eq!(answers.len(), sec_matrix::ANSWERS.len());
    }

    #[test]
    fn a_role_actor_is_the_prefix_and_the_key() {
        assert_eq!(sec_matrix::role_actor("guest"), "role-guest");
    }
}

/// The files of a build that *About* offers (COMP-01): the parts list in two formats (the
/// `CycloneDX` one with the VEX statements) and the third-party notices. `xtask` writes them (into the folder `bb-api` embeds, and into the release
/// folder), `bb-api` reads them; the endings and the names are written here once.
pub mod about {
    /// The ending of the parts list as `CycloneDX`.
    pub const CYCLONEDX_END: &str = ".cdx.json";
    /// The ending of the parts list as SPDX.
    pub const SPDX_END: &str = ".spdx.json";
    /// The ending of the third-party notices.
    pub const NOTICES_END: &str = "-notices.txt";
    /// The ending of the separate file of VEX statements that releases up to 0.6.0 published; the
    /// statements are in the `CycloneDX` parts list now, and `cargo xtask release repack` reads
    /// the old file. The program does not carry it.
    pub const VEX_END: &str = ".vex.json";

    /// The name of a file inside the folder that `bb-api` embeds: the same for every version.
    #[must_use]
    pub fn embedded_name(end: &str) -> String {
        format!("parts{end}")
    }

    /// The name a file is saved under and has in a release: it names the version.
    #[must_use]
    pub fn release_name(version: &str, end: &str) -> String {
        format!("bugaboo-{version}{end}")
    }
}

/// The addresses that say whether a server is up, for service managers and the try-out of the
/// install (`cargo xtask try-install`), which ask before anybody signs in.
pub mod health {
    /// Answers 200 while the server process runs.
    pub const LIVE: &str = "/health/live";
    /// Answers 200 when the server can serve: its data folder and its database are there; 503
    /// when something is missing.
    pub const READY: &str = "/health/ready";
}
