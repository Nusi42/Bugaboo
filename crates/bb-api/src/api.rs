//! The API below `/api/v1`: its routes, and the rules every API request goes through.
//!
//! Each route is described once, with `#[utoipa::path]` on its handler; [`routes`] collects
//! them, and the router and the OpenAPI document (`crate::openapi`) both come from that list, so
//! they cannot disagree (ADR-0008). Changes that break clients need a new version prefix and an
//! ADR.
//!
//! Rules for all API requests, applied by [`rules`]:
//! - the client network is counted against the rate limit (`crate::limits`);
//! - a request has [`TIME_LIMIT`] to finish, which also ends a body that arrives too slowly
//!   (M1-F06), and a body may be [`BODY_LIMIT_BYTES`] big;
//! - a request that changes something must come from one of Bugaboo's own pages ([`origin_check`])
//!   and, when it carries a session, with the token of that session (`auth::csrf_check`); a
//!   request that comes with an access key (`Authorization: Bearer bb_…`) and no session cookie is
//!   from a script: it has no cookie for a forged request to ride on, and a page of another
//!   website cannot send that header (there is no CORS), so it needs neither;
//! - a request that comes with an access key counts against the key as well (`limits`);
//! - every answer has its cache rule, and every read an `ETag` and a `304` (`crate::etag`);
//! - every error answer is problem+json with the request ID (`crate::errors`).

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::{DefaultBodyLimit, Request};
use axum::http::{HeaderMap, Method, header};
use axum::middleware::{Next, from_fn, from_fn_with_state};
use axum::response::{IntoResponse as _, Response};
use bb_core::ErrorCode;
use bb_core::own_fields::Edit;
use serde::{Deserialize, Deserializer, Serialize};
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::errors::{self, ApiError};
use crate::etag;
use crate::limits::{self, Limits};
use crate::logging::Scheme;
use crate::openapi;
use crate::web::decode_path;

mod about;
mod access_bodies;
mod access_keys;
mod admin;
mod agent_history;
mod agent_requests;
mod agent_work;
mod agent_work_bodies;
mod agents;
mod ai_guide;
mod ai_setup;
mod assignments;
mod assistant;
mod auth;
mod auth_factors;
mod auth_people;
mod auth_sign_in;
mod backups;
mod board;
mod bodies;
mod calendar;
mod check_access;
mod comments;
mod dashboards;
mod data_exports;
mod date_range;
mod document_links;
mod documents;
mod editing;
mod field_permissions;
mod fields;
mod file_storage;
mod files;
mod follow;
mod groups;
mod handles;
mod history;
mod issue_dates;
mod issue_item;
mod issue_types;
mod issues;
mod keep_rules;
mod layouts;
mod many_changes;
mod me_profile;
mod my_agent_work;
mod never_sent;
mod notifications;
mod oauth;
mod offers;
mod organization_agents;
mod own_access;
mod own_permissions;
mod people;
mod people_state;
mod people_visibility;
mod pins;
mod previews;
mod projects;
mod projects_move;
mod ready_made;
mod recently_opened;
mod relation_map;
mod relations;
mod releases;
mod roles;
mod runs;
mod saved_searches;
mod search;
mod search_mail;
mod search_totals;
mod second_step_gap;
mod settings;
mod several_agents;
mod tags;
mod themes;
mod time;
mod time_entries;
mod time_totals;
mod timeline;
mod timeline_bar;
mod timeline_factor;
mod virus_check;
mod work_times;
mod workflows;
mod working_hours;

pub use admin::ProbeHandle;
pub(crate) use auth::Info;
pub use auth::{AuthHandle, request_info};
pub(crate) use oauth::app_routes as oauth_app_routes;

/// The first part of every API address.
pub(crate) const API_PREFIX: &str = "api";

/// The version prefix of the routes below (ADR-0008).
pub const VERSION_PATH: &str = "/api/v1";

/// A request that has not finished after this long is stopped. Routes that need longer (file
/// uploads, exports) get their own, larger limit when they exist.
pub const TIME_LIMIT: Duration = Duration::from_secs(30);

/// The biggest request body the API accepts, unless a route sets its own limit.
pub const BODY_LIMIT_BYTES: usize = 1024 * 1024;

/// What `GET /api/v1/status` answers: the server is up.
#[derive(Serialize, ToSchema)]
pub(crate) struct ServerStatus {
    /// Always `ok`; an answer at all means the server is running.
    status: StatusValue,
}

/// The only value a status can have today.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
enum StatusValue {
    Ok,
}

/// Whether the server is up. Open to everyone, and the example route of the API skeleton.
#[utoipa::path(
    get,
    path = "/api/v1/status",
    operation_id = "getStatus",
    tag = "server",
    responses((status = 200, description = "The server is running.", body = ServerStatus))
)]
async fn get_status() -> axum::Json<ServerStatus> {
    axum::Json(ServerStatus {
        status: StatusValue::Ok,
    })
}

/// The description of this API (OpenAPI 3.1), for tools and for the generated browser client.
#[utoipa::path(
    get,
    path = "/api/v1/openapi.json",
    operation_id = "getOpenApi",
    tag = "server",
    responses((
        status = 200,
        description = "The OpenAPI document of this API.",
        content_type = "application/json",
        body = Object
    ))
)]
async fn get_openapi() -> Response {
    ([(header::CONTENT_TYPE, crate::JSON_TYPE)], openapi::json()).into_response()
}

/// Every route of the API with its description. `limits` holds the per-network limit for the
/// routes that try a password, a code or a secret.
pub(crate) fn routes<S>(limits: &Arc<Limits>) -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    AuthHandle: axum::extract::FromRef<S>,
    ProbeHandle: axum::extract::FromRef<S>,
{
    OpenApiRouter::with_openapi(openapi::base())
        .routes(routes!(get_status))
        .routes(routes!(get_openapi))
        .merge(auth::routes(limits))
        .merge(access_keys::routes())
        .merge(agent_work::routes())
        .merge(my_agent_work::routes())
        .merge(agents::routes())
        .merge(agent_history::routes())
        .merge(several_agents::routes())
        .merge(organization_agents::routes())
        .merge(agent_requests::routes())
        .merge(second_step_gap::routes())
        .merge(admin::routes())
        .merge(virus_check::routes())
        .merge(file_storage::routes())
        .merge(backups::routes())
        .merge(settings::routes())
        .merge(projects::routes())
        .merge(fields::routes())
        .merge(issue_types::routes())
        .merge(ai_guide::routes())
        .merge(never_sent::routes())
        .merge(oauth::routes())
        .merge(offers::routes())
        .merge(layouts::routes())
        .merge(workflows::routes())
        .merge(issues::routes())
        .merge(issue_dates::routes())
        .merge(search::routes(limits))
        .merge(timeline::routes(limits))
        .merge(board::routes(limits))
        .merge(calendar::routes(limits))
        .merge(timeline_factor::routes())
        .merge(relations::routes())
        .merge(relation_map::routes(limits))
        .merge(releases::routes())
        .merge(documents::routes())
        .merge(documents::search_routes(limits))
        .merge(document_links::routes())
        .merge(ready_made::routes())
        .merge(tags::routes())
        .merge(many_changes::routes())
        .merge(runs::routes())
        .merge(comments::routes())
        .merge(files::routes())
        .merge(history::routes())
        .merge(follow::routes())
        .merge(pins::routes())
        .merge(recently_opened::routes())
        .merge(own_permissions::routes())
        .merge(saved_searches::routes())
        .merge(dashboards::routes(limits))
        .merge(search_mail::routes())
        .merge(themes::routes())
        .merge(data_exports::routes())
        .merge(working_hours::routes())
        .merge(keep_rules::routes())
        .merge(work_times::routes())
        .merge(notifications::routes())
        .merge(ai_setup::routes())
        .merge(assistant::routes())
        .merge(handles::routes())
        .merge(me_profile::routes())
        .merge(people::routes())
        .merge(people_state::routes())
        .merge(groups::routes())
        .merge(roles::routes())
        .merge(about::routes())
        .merge(own_access::routes())
        .merge(assignments::routes())
        .merge(field_permissions::routes())
        .merge(people_visibility::routes())
        .merge(check_access::routes())
        .merge(editing::routes())
        .merge(time::routes())
        .merge(time_entries::routes())
        .merge(time_totals::routes())
}

/// Whether the address belongs to the API. Escapes are decoded first; an address with a
/// malformed escape is judged as written, and `.` and `..` parts are ignored, so no spelling
/// of an API address ends up as a page or a 405.
pub(crate) fn is_api(path: &str) -> bool {
    starts_with_one_of(path, &[API_PREFIX])
}

/// Whether a request to the address counts against the limit of its network: the API, the MCP
/// server and the routes where apps register and swap codes (SEC-14). Pages, files, health
/// checks and the metadata documents are not counted.
pub(crate) fn is_counted(path: &str) -> bool {
    starts_with_one_of(
        path,
        &[
            API_PREFIX,
            first_part(bb_core::oauth::MCP_PATH),
            first_part(bb_core::oauth::TOKEN_PATH),
        ],
    )
}

/// The first part of an address of the server (`/oauth/token` → `oauth`).
fn first_part(path: &str) -> &str {
    path.trim_start_matches('/')
        .split('/')
        .next()
        .unwrap_or_default()
}

/// Whether the first part of the address is one of `parts`. Escapes are decoded first; an address
/// with a malformed escape is judged as written, and `.` and `..` parts are ignored.
fn starts_with_one_of(path: &str, parts: &[&str]) -> bool {
    let decoded = decode_path(path).unwrap_or_else(|| path.to_owned());
    decoded
        .split('/')
        .find(|part| !part.is_empty() && *part != "." && *part != "..")
        .is_some_and(|first| parts.iter().any(|part| first.eq_ignore_ascii_case(part)))
}

/// The access key a request presents: `Authorization: Bearer bb_…`. Anything else in that header
/// is no key and is left alone, so a page's own requests never meet this.
pub(crate) fn presented_key(headers: &HeaderMap) -> Option<&str> {
    bearer_token(headers).filter(|key| bb_auth::looks_like_access_key(key))
}

/// The token a request presents: `Authorization: Bearer <token>`, of whatever kind. The one place
/// that reads the header; `presented_key` keeps the access keys among them, and the MCP server
/// takes the access tokens of apps as well.
#[must_use]
pub fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
        .map(str::trim)
        .filter(|token| !token.is_empty())
}

/// Whether the request comes from a script with an access key: it presents one and has no
/// session cookie. A request with a cookie is judged as a request of a browser, key or not.
pub(crate) fn is_key_request(headers: &HeaderMap) -> bool {
    presented_key(headers).is_some() && crate::cookies::Cookie::Session.read(headers).is_none()
}

/// Puts the rules for API requests around `router`.
///
/// The layers apply to requests below `/api` only; pages, files and health checks pass through
/// untouched.
pub(crate) fn rules(router: Router, limits: Arc<Limits>, auth: AuthHandle) -> Router {
    router
        // Innermost: the cache rules and ETags are made from the answer the route gave.
        .layer(from_fn(etag::cache_rules))
        // Innermost of the checks on changes: the origin is judged first, then the token.
        .layer(from_fn_with_state(auth, auth::csrf_check))
        .layer(from_fn(origin_check))
        .layer(from_fn(time_limit))
        .layer(from_fn_with_state(
            Arc::clone(&limits),
            limits::limit_access_keys,
        ))
        .layer(from_fn_with_state(limits, limits::limit_requests))
        .layer(DefaultBodyLimit::max(BODY_LIMIT_BYTES))
        .layer(from_fn(errors::add_request_id))
}

/// Whether a request with this method changes something: any method but GET, HEAD and OPTIONS.
pub(crate) fn changes(method: &Method) -> bool {
    !matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS)
}

/// Refuses a request that changes something (see [`changes`]) below `/api`
/// unless it comes from the server's own origin: `Origin` names the same host as `Host`, or, when
/// the browser sent no `Origin`, `Sec-Fetch-Site` is `same-origin`. With neither the request is
/// refused (fail closed). This is the second layer after `SameSite` cookies and the CSRF token.
async fn origin_check(request: Request, next: Next) -> Response {
    if changes(request.method())
        && is_api(request.uri().path())
        && !is_key_request(request.headers())
        && !is_same_origin(&request)
    {
        return ApiError::new(ErrorCode::WrongOrigin).into_response();
    }
    next.run(request).await
}

/// The server's own origin is the scheme the browser used (see [`Scheme`]) and the authority it
/// asked for: the one in the address of the request when there is one (HTTP/2 and absolute-form
/// requests carry no `Host` header), else the `Host` header.
fn is_same_origin(request: &Request) -> bool {
    same_origin(request.headers(), request.uri(), request.extensions())
}

/// [`is_same_origin`] for the code that reads requests outside this crate (the MCP server): the
/// parts of the request.
#[must_use]
pub fn is_same_origin_of(parts: &axum::http::request::Parts) -> bool {
    same_origin(&parts.headers, &parts.uri, &parts.extensions)
}

fn same_origin(
    headers: &HeaderMap,
    uri: &axum::http::Uri,
    extensions: &axum::http::Extensions,
) -> bool {
    let text = |name| headers.get(name).and_then(|value| value.to_str().ok());
    if let Some(origin) = text(header::ORIGIN) {
        let authority = uri
            .authority()
            .map(axum::http::uri::Authority::as_str)
            .or_else(|| text(header::HOST));
        let scheme = extensions.get::<Scheme>().map_or("http", |scheme| scheme.0);
        // `null` and anything that is not scheme://host[:port] never match.
        return authority.is_some_and(|authority| {
            origin.eq_ignore_ascii_case(&format!("{scheme}://{authority}"))
        });
    }
    text(axum::http::HeaderName::from_static("sec-fetch-site")) == Some("same-origin")
}

/// The question to the assistant has no fixed time limit (WP-15: with *No limit* a question may run
/// as long as it needs). It ends with the answer, or when the client disconnects, which drops it.
const UNLIMITED_PATHS: [&str; 1] = ["/api/v1/assistant/questions"];

/// Whether the request is held to [`TIME_LIMIT`]: an API request, but not the assistant's question.
fn has_time_limit(path: &str) -> bool {
    is_api(path) && !UNLIMITED_PATHS.contains(&path)
}

/// Stops an API request that takes longer than [`TIME_LIMIT`].
async fn time_limit(request: Request, next: Next) -> Response {
    if !has_time_limit(request.uri().path()) {
        return next.run(request).await;
    }
    match tokio::time::timeout(TIME_LIMIT, next.run(request)).await {
        Ok(response) => response,
        Err(_) => ApiError::new(ErrorCode::TimedOut).into_response(),
    }
}

/// The answer for a wrong method on a known address.
pub(crate) async fn method_not_allowed() -> ApiError {
    ApiError::new(ErrorCode::MethodNotAllowed)
}

/// The answer for an address below `/api` that does not exist.
pub(crate) fn not_found() -> Response {
    ApiError::new(ErrorCode::NotFound).into_response()
}

/// The word of the API for a word that is stored with underscores: the same word with hyphens.
pub(crate) fn api_word(stored: &str) -> String {
    stored.replace('_', "-")
}

/// The stored word for a word of the API, or nothing when the word is written with underscores:
/// the API has one spelling, and `issue_type` is not a word of it.
pub(crate) fn stored_word(word: &str) -> Option<String> {
    (!word.contains('_')).then(|| word.replace('-', "_"))
}

#[cfg(test)]
mod word_tests {
    use super::{api_word, stored_word};

    #[test]
    fn a_word_goes_to_the_api_and_back_and_the_underscore_form_is_refused() {
        assert_eq!(api_word("issue_type"), "issue-type");
        assert_eq!(stored_word("issue-type").as_deref(), Some("issue_type"));
        assert_eq!(stored_word("issue").as_deref(), Some("issue"));
        assert_eq!(stored_word("issue_type"), None);
    }
}

/// A name, in a request: the name of a copy of a role, of a new group, of a tag to put on an issue;
/// and a person's own name, in a request and its answer (PRIV-06).
#[derive(Deserialize, Serialize, ToSchema)]
pub(crate) struct NameBody {
    /// The name.
    pub(crate) name: String,
}

impl bb_policy::Masked for NameBody {}

/// An e-mail address, in a request or an answer: where a sign-up link goes, whom to invite, whom an
/// invitation is for.
#[derive(Deserialize, Serialize, ToSchema)]
pub(crate) struct EmailBody {
    /// The e-mail address.
    pub(crate) email: String,
}

/// The ID in an address of the API; a text that is no ID names nothing, so it is not found.
pub(crate) fn path_id<Id: std::str::FromStr>(text: &str) -> Result<Id, ApiError> {
    text.parse().map_err(|_| ApiError::new(ErrorCode::NotFound))
}

/// Whether a field named in a request is one of the words of built-in fields that left the
/// catalogue (`bb_core::fields::RETIRED_FIELD_WORDS`): the API accepts it and does nothing with it
/// (ADR-0035, amendment of the starter fields; ADR-0008).
pub(crate) fn is_retired_field(word: &str) -> bool {
    bb_core::fields::RETIRED_FIELD_WORDS.contains(&word)
}

/// The ID in a request body or query; a text that is no ID is not a valid request.
pub(crate) fn body_id<Id: std::str::FromStr>(text: &str) -> Result<Id, ApiError> {
    text.parse()
        .map_err(|_| ApiError::new(ErrorCode::InvalidRequest))
}

/// The IDs in a request body, each one an ID or the whole request is not valid.
pub(crate) fn body_ids<Id: std::str::FromStr>(texts: &[String]) -> Result<Vec<Id>, ApiError> {
    texts.iter().map(|text| body_id(text)).collect()
}

/// A member that is `Clear` when the request says `null` and `Keep` when it says nothing
/// (`#[serde(default, deserialize_with = "crate::api::null_or_value")]`).
pub(crate) fn null_or_value<'de, D, T>(deserializer: D) -> Result<Edit<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Edit::said)
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use axum::routing::{get, post};
    use bb_dev_words::accounts::PUBLIC_URL;
    use tower::ServiceExt as _;

    use super::*;
    use crate::errors::ApiJson;

    #[test]
    fn m7_wp15_every_api_request_has_a_time_limit_but_the_question_to_the_assistant() {
        assert!(has_time_limit("/api/v1/issues"));
        assert!(has_time_limit("/api/v1/assistant/apply"));
        assert!(!has_time_limit("/api/v1/assistant/questions"));
        assert!(!has_time_limit("/index.html"));
    }

    #[test]
    fn sec_14_the_mcp_server_and_the_sign_in_of_apps_count_against_the_network() {
        for path in [
            "/api/v1/issues",
            "/mcp",
            "/MCP",
            "/oauth/token",
            "/oauth/register",
            "/./oauth/%74oken",
        ] {
            assert!(is_counted(path), "{path}");
        }
        for path in [
            "/",
            "/assets/app.js",
            "/health/live",
            "/.well-known/oauth-authorization-server",
            "/connect",
            "/mcpx",
        ] {
            assert!(!is_counted(path), "{path}");
        }
    }

    /// `wait_for_work` holds its answer for up to `WAIT_SECONDS_MOST` (ADR-0029, amendment M9):
    /// the MCP server is not under the API's limit, so nothing cuts a long wait short.
    #[test]
    fn ai_36_the_mcp_server_is_not_held_to_the_time_limit_of_the_api() {
        assert!(!has_time_limit(bb_core::oauth::MCP_PATH));
        assert!(
            bb_core::agent_work::WAIT_SECONDS_MOST > TIME_LIMIT.as_secs(),
            "a wait is longer than the limit of the API"
        );
    }

    /// The host and port of the public address.
    fn authority() -> &'static str {
        PUBLIC_URL.strip_prefix("https://").unwrap()
    }

    /// The public address with another scheme.
    fn with_scheme(scheme: &str) -> String {
        format!("{scheme}://{}", authority())
    }

    fn change(origin: Option<&str>, fetch_site: Option<&str>, method: &str) -> Request<Body> {
        change_with(origin, fetch_site, method, "https")
    }

    fn change_with(
        origin: Option<&str>,
        fetch_site: Option<&str>,
        method: &str,
        scheme: &'static str,
    ) -> Request<Body> {
        let mut request = Request::builder()
            .method(method)
            .uri("/api/v1/echo")
            .header(header::HOST, authority())
            .header(header::CONTENT_TYPE, "application/json");
        if let Some(origin) = origin {
            request = request.header(header::ORIGIN, origin);
        }
        if let Some(site) = fetch_site {
            request = request.header("sec-fetch-site", site);
        }
        let mut request = request.body(Body::from("{}")).unwrap();
        request.extensions_mut().insert(Scheme(scheme));
        request
    }

    #[tokio::test]
    async fn sec_06_changes_must_come_from_the_servers_own_origin() {
        let own = Some(PUBLIC_URL);
        let allowed = [
            change(own, None, "POST"),
            change(own, Some("cross-site"), "POST"),
            change(None, Some("same-origin"), "DELETE"),
            change(Some(&PUBLIC_URL.to_uppercase()), None, "POST"),
        ];
        for request in allowed {
            let method = request.method().clone();
            let response = app().oneshot(request).await.unwrap();
            assert_ne!(response.status(), StatusCode::FORBIDDEN, "{method}");
        }
        let refused = [
            change(Some("https://evil.test"), None, "POST"),
            change(Some("https://evil.test"), Some("same-origin"), "POST"),
            change(
                PUBLIC_URL.rsplit_once(':').map(|(host, _)| host),
                None,
                "POST",
            ),
            change(Some("null"), None, "PUT"),
            change(None, Some("cross-site"), "POST"),
            change(None, Some("same-site"), "PATCH"),
            change(None, Some("none"), "POST"),
            change(None, None, "POST"),
        ];
        for request in refused {
            let response = app().oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::FORBIDDEN);
            assert_eq!(code_of(response).await, "request.wrong-origin");
        }
    }

    #[tokio::test]
    async fn sec_06_the_scheme_must_match_too() {
        // An http origin against an https server, and the other way round, is another origin.
        let http_origin = change(Some(&with_scheme("http")), None, "POST");
        let response = app().oneshot(http_origin).await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        let secure_origin = change_with(Some(PUBLIC_URL), None, "POST", "http");
        let response = app().oneshot(secure_origin).await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        let plain = change_with(Some(&with_scheme("http")), None, "POST", "http");
        let response = app().oneshot(plain).await.unwrap();
        assert_ne!(response.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn sec_06_the_authority_of_the_address_counts_when_there_is_no_host_header() {
        // HTTP/2 and absolute-form requests have no Host header; the address holds the authority.
        let mut request = Request::builder()
            .method("POST")
            .uri(format!("{PUBLIC_URL}/api/v1/echo"))
            .header(header::ORIGIN, PUBLIC_URL)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from("{}"))
            .unwrap();
        request.extensions_mut().insert(Scheme("https"));
        assert!(request.headers().get(header::HOST).is_none());
        let response = app().oneshot(request).await.unwrap();
        assert_ne!(response.status(), StatusCode::FORBIDDEN);

        let mut other = Request::builder()
            .method("POST")
            .uri(format!("{PUBLIC_URL}/api/v1/echo"))
            .header(header::ORIGIN, "https://evil.test")
            .body(Body::from("{}"))
            .unwrap();
        other.extensions_mut().insert(Scheme("https"));
        let response = app().oneshot(other).await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn sec_06_reads_and_pages_need_no_origin() {
        for method in ["GET", "HEAD", "OPTIONS"] {
            let response = app().oneshot(change(None, None, method)).await.unwrap();
            assert_ne!(response.status(), StatusCode::FORBIDDEN, "{method}");
        }
        let page = Request::post("/slow-page").body(Body::empty()).unwrap();
        let response = app().oneshot(page).await.unwrap();
        assert_ne!(response.status(), StatusCode::FORBIDDEN);
    }
    use crate::limits::LimitsConfig;

    async fn echo(ApiJson(value): ApiJson<serde_json::Value>) -> axum::Json<serde_json::Value> {
        axum::Json(value)
    }

    async fn slow() {
        tokio::time::sleep(Duration::from_hours(1)).await;
    }

    /// Routes that read a body and that never finish, with the rules of the API around them.
    fn app() -> Router {
        let routes = Router::new()
            .route("/api/v1/echo", post(echo))
            .route("/api/v1/slow", get(slow))
            .route("/slow-page", get(slow));
        rules(
            routes,
            Limits::new(LimitsConfig::default()),
            AuthHandle::none(),
        )
    }

    async fn code_of(response: Response) -> String {
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        body["code"].as_str().unwrap().to_owned()
    }

    fn post_json(body: Vec<u8>) -> Request<Body> {
        Request::post("/api/v1/echo")
            .header(header::HOST, "bugaboo.test")
            .header(header::ORIGIN, "http://bugaboo.test")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body))
            .unwrap()
    }

    #[tokio::test]
    async fn sec_14_a_body_up_to_the_limit_is_read_and_a_bigger_one_is_refused_as_problem_json() {
        let small = app()
            .oneshot(post_json(br#"{"a":1}"#.to_vec()))
            .await
            .unwrap();
        assert_eq!(small.status(), StatusCode::OK);

        let mut big = br#"{"a":""#.to_vec();
        big.extend(std::iter::repeat_n(b'x', BODY_LIMIT_BYTES));
        big.extend_from_slice(br#""}"#);
        let refused = app().oneshot(post_json(big)).await.unwrap();
        assert_eq!(refused.status(), StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(
            refused.headers()[header::CONTENT_TYPE],
            "application/problem+json"
        );
        assert_eq!(code_of(refused).await, "request.too-large");
    }

    #[tokio::test(start_paused = true)]
    async fn sec_10_an_api_request_that_takes_too_long_is_stopped_but_a_page_is_not() {
        let slow = Request::get("/api/v1/slow").body(Body::empty()).unwrap();
        let stopped = app().oneshot(slow).await.unwrap();
        assert_eq!(stopped.status(), StatusCode::REQUEST_TIMEOUT);
        assert_eq!(code_of(stopped).await, "request.timed-out");

        // Not an API address: no time limit of the API applies (the hour passes in paused time).
        let page = Request::get("/slow-page").body(Body::empty()).unwrap();
        let finished = app().oneshot(page).await.unwrap();
        assert_eq!(finished.status(), StatusCode::OK);
    }

    #[test]
    fn dist_01_every_spelling_of_an_api_address_is_an_api_address() {
        for path in [
            "/api",
            "/api/",
            "/api/x",
            "/API/x",
            "/%61pi/x",
            "/./api/x",
            "/%2e/api/x",
            "/api/%zz",
        ] {
            assert!(is_api(path), "{path}");
        }
        for path in [
            "/",
            bb_api_words::health::LIVE,
            "/apiary",
            "/assets/api",
            "/issues/api",
        ] {
            assert!(!is_api(path), "{path}");
        }
    }
}
