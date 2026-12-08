//! Hosts lab accounts and their operator UI on the configured web origin.

use std::{future::Future, path::Path};

use anyhow::{ensure, Context, Result};
use axum::{
    extract::{DefaultBodyLimit, Path as RoutePath, Request, State},
    http::{
        header::{AUTHORIZATION, CACHE_CONTROL, CONTENT_TYPE, COOKIE, HOST, ORIGIN, SET_COOKIE},
        request::Parts,
        HeaderMap, HeaderValue, Method, StatusCode,
    },
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post, put},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::{
    accounts::{
        Account, AccountInputError, AccountStore, DashboardSession, PasswordWorkBusy,
        SESSION_DURATION_SECONDS,
    },
    bad_request, checked_origin, internal, not_found, Host, HttpResult,
};
use std::sync::Arc;

/// Owns the hosted accounts and allows browser authority on one web origin.
pub(super) struct Dashboard {
    pub accounts: AccountStore,
    origin: String,
    authority: String,
    public_authority: String,
    cookie_name: String,
    secure: bool,
}

impl Dashboard {
    /// Opens lab accounts on the configured dashboard origin. Trusted games may share that origin.
    pub async fn open(store: &Path, public_url: &str, admin_url: &str) -> Result<Self> {
        let origin = checked_origin(admin_url)?;
        let admin = reqwest::Url::parse(&origin)?;
        let public = reqwest::Url::parse(public_url)?;
        ensure!(
            origin == public_url
                || admin.host_str().map(|value| value.trim_end_matches('.'))
                    != public.host_str().map(|value| value.trim_end_matches('.')),
            "use the same origin or give the administrator site a different hostname"
        );
        let public_authority = authority(public_url)?.to_owned();
        let authority = authority(&origin)?.to_owned();
        let secure = admin.scheme() == "https";
        Ok(Self {
            accounts: AccountStore::open(store).await?,
            cookie_name: session_cookie_name(&admin),
            origin,
            authority,
            public_authority,
            secure,
        })
    }

    /// Checks the browser-supplied origin before processing credential or state changes.
    fn verify_origin(&self, headers: &HeaderMap) -> HttpResult<()> {
        if headers.get(ORIGIN).and_then(|value| value.to_str().ok()) == Some(self.origin.as_str()) {
            return Ok(());
        }
        Err(forbidden("Invalid administrator origin"))
    }

    /// Formats the session or removal cookie using the same attributes.
    fn cookie(&self, token: &str, max_age: u64) -> HttpResult<HeaderValue> {
        let secure = if self.secure { "Secure; " } else { "" };
        HeaderValue::from_str(&format!(
            "{}={token}; Path=/; Max-Age={max_age}; {secure}HttpOnly; SameSite=Strict",
            self.cookie_name
        ))
        .map_err(internal)
    }

    /// Looks up a session cookie and checks CSRF on methods with side effects.
    async fn browser_session(&self, parts: &Parts) -> HttpResult<DashboardSession> {
        let token = self
            .session_token(&parts.headers)
            .ok_or_else(unauthorized)?;
        let session = self
            .accounts
            .session(token)
            .await
            .map_err(internal)?
            .ok_or_else(unauthorized)?;
        if !matches!(parts.method, Method::GET | Method::HEAD | Method::OPTIONS) {
            self.verify_origin(&parts.headers)?;
            if parts
                .headers
                .get("x-csrf-token")
                .and_then(|value| value.to_str().ok())
                != Some(session.csrf.as_str())
            {
                return Err(forbidden("Invalid CSRF token"));
            }
        }
        Ok(session)
    }

    /// Reads an opaque cookie without treating unrelated cookies as credentials.
    fn session_token<'a>(&self, headers: &'a HeaderMap) -> Option<&'a str> {
        headers
            .get_all(COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(';'))
            .filter_map(|pair| pair.trim().split_once('='))
            .find_map(|(name, token)| (name == self.cookie_name).then_some(token))
    }
}

/// Names the host-only cookie for a canonical origin. Cookies ignore ports, so
/// alternate-port dashboards need distinct names. Default ports retain their
/// existing names, including browser prefix enforcement on HTTPS.
fn session_cookie_name(admin: &reqwest::Url) -> String {
    let base = if admin.scheme() == "https" {
        "__Host-parlando_host"
    } else {
        "parlando_host"
    };
    match admin.port() {
        Some(_) => {
            let origin = admin.origin().ascii_serialization();
            format!("{base}_{:x}", Sha256::digest(origin.as_bytes()))
        }
        None => base.to_owned(),
    }
}

/// Mounts management UI and account endpoints with a shared origin check.
pub(super) fn routes() -> Router<Arc<Host>> {
    Router::new()
        .route("/", get(page))
        .route("/admin/dashboard.js", get(javascript))
        .route("/admin/dashboard.css", get(stylesheet))
        .route("/admin/templates/:name", get(template_asset))
        .route("/api/hosting/templates", get(list_document_templates).post(save_document_template).layer(DefaultBodyLimit::max(1024 * 1024)))
        .route("/api/hosting/templates/:id", delete(delete_document_template))
        .route("/admin/assets/parlando-mark.svg", get(parlando_mark))
        .route(
            "/admin/assets/parlando-wordmark.svg",
            get(parlando_wordmark),
        )
        .route("/admin/assets/palette.css", get(parlando_palette))
        .route("/api/hosting/auth/setup", get(setup_status).post(setup))
        .route("/api/hosting/auth/login", post(login))
        .route("/api/hosting/auth/logout", post(logout))
        .route("/api/hosting/cli/start", post(cli_start))
        .route("/api/hosting/cli/approve", post(cli_approve))
        .route("/api/hosting/cli/exchange", post(cli_exchange))
        .route("/api/hosting/auth/session", get(session))
        .route("/api/hosting/dashboard", get(index))
        .route(
            "/api/hosting/accounts",
            get(list_accounts).post(create_account),
        )
        .route("/api/hosting/accounts/:id", put(change_account))
        .route("/api/hosting/audit", get(audit_events))
        .layer(DefaultBodyLimit::max(16 * 1024))
        .layer(middleware::from_fn(response_headers))
}

/// Gets the authority from a validated canonical origin.
fn authority(url: &str) -> Result<&str> {
    url.split_once("://")
        .map(|(_, value)| value)
        .context("missing origin authority")
}

/// Accepts the original trusted proxy Host header or the HTTP/2 request authority.
fn matches_authority(parts: &Parts, expected: &str) -> bool {
    let header = parts
        .headers
        .get(HOST)
        .and_then(|value| value.to_str().ok());
    let uri = parts.uri.authority().map(|value| value.as_str());
    match (header, uri) {
        (Some(header), Some(uri)) => {
            header.eq_ignore_ascii_case(expected) && uri.eq_ignore_ascii_case(expected)
        }
        (Some(value), None) | (None, Some(value)) => value.eq_ignore_ascii_case(expected),
        (None, None) => false,
    }
}

/// Reads the configured surface for a request after validating its hostname.
fn admin<'a>(host: &'a Host, parts: &Parts) -> HttpResult<&'a Dashboard> {
    host.dashboard
        .as_ref()
        .filter(|dashboard| matches_authority(parts, &dashboard.authority))
        .ok_or_else(not_found)
}

/// Identifies requests to the configured administrator origin before game dispatch.
pub(super) fn administrator_origin_allowed(host: &Host, parts: &Parts) -> bool {
    admin(host, parts).is_ok()
}

/// Resolves the game dashboard's authenticated audit actor and CSRF token.
/// Mutations must pass the same origin and CSRF checks as host dashboard mutations.
pub(super) async fn game_session(host: &Host, parts: &Parts) -> HttpResult<(String, String)> {
    let session = admin(host, parts)?.browser_session(parts).await?;
    Ok((actor_name(&session), session.csrf))
}

/// Restricts participant routes to the public authority, which may also serve the dashboard.
pub(super) fn participant_origin_allowed(host: &Host, parts: &Parts) -> bool {
    let Some(dashboard) = &host.dashboard else {
        return true;
    };
    matches_authority(parts, &dashboard.public_authority)
}

/// Accepts an account-bound deployment token or the existing authenticated dashboard session.
pub(super) async fn management_actor(host: &Host, parts: &Parts) -> HttpResult<String> {
    if let Some(header) = parts.headers.get(AUTHORIZATION) {
        let token = header
            .to_str()
            .ok()
            .and_then(|s| s.strip_prefix("Bearer "))
            .ok_or_else(unauthorized)?;
        let dashboard = host.dashboard.as_ref().ok_or_else(unauthorized)?;
        let account = dashboard
            .accounts
            .deploy_account(token)
            .await
            .map_err(internal)?
            .ok_or_else(unauthorized)?;
        return Ok(format!("account:{}:{}", account.id, account.username));
    }
    let session = admin(host, parts)
        .map_err(|_| unauthorized())?
        .browser_session(parts)
        .await?;
    Ok(actor_name(&session))
}

/// Opens a short-lived device request and directs the CLI to this host's configured dashboard.
async fn cli_start(State(host): State<Arc<Host>>) -> HttpResult<Json<Value>> {
    let dashboard = host.dashboard.as_ref().ok_or_else(not_found)?;
    // Pairing advertises the admin URL. Publish it only after the first admin has claimed the host.
    if dashboard.accounts.is_empty().await.map_err(internal)? {
        return Err((
            StatusCode::CONFLICT,
            "Create the first administrator before signing in with the CLI.".into(),
        ));
    }
    let (device, code) = dashboard
        .accounts
        .start_cli_login()
        .await
        .map_err(internal)?
        .ok_or((
            StatusCode::TOO_MANY_REQUESTS,
            "Too many pending CLI sign-ins. Try again later.".into(),
        ))?;
    Ok(Json(
        json!({"device":device,"code":code,"url":format!("{}/?cli-login",dashboard.origin)}),
    ))
}

/// Requires dashboard authentication, same-origin CSRF protection, and the code shown by the CLI.
async fn cli_approve(State(host): State<Arc<Host>>, request: Request) -> HttpResult<Json<Value>> {
    let (parts, body) = request.into_parts();
    let dashboard = admin(&host, &parts)?;
    let session = dashboard.browser_session(&parts).await?;
    #[derive(Deserialize)]
    struct Approval {
        code: String,
    }
    let Json(input) = parse_json::<Approval>(parts, body, &host).await?;
    if !dashboard
        .accounts
        .approve_cli(&input.code, &session)
        .await
        .map_err(internal)?
    {
        return Err(bad_request(
            "This sign-in code is incorrect, expired, or already used.",
        ));
    }
    Ok(Json(json!({"approved":true})))
}

/// Returns a deploy-only credential to the requesting terminal after browser approval.
async fn cli_exchange(
    State(host): State<Arc<Host>>,
    Json(input): Json<DeviceRequest>,
) -> HttpResult<Json<Value>> {
    let dashboard = host.dashboard.as_ref().ok_or_else(not_found)?;
    let token = dashboard
        .accounts
        .exchange_cli(&input.device)
        .await
        .map_err(internal)?;
    Ok(Json(json!({"token":token})))
}

/// Private polling secret issued to the initiating CLI and never included in a browser URL.
#[derive(Deserialize)]
struct DeviceRequest {
    device: String,
}

/// Formats an audit identity with its durable ID and display name.
fn actor_name(session: &DashboardSession) -> String {
    format!(
        "account:{}:{}",
        session.account.id, session.account.username
    )
}

/// Writes an audit attempt before allowing a protected operation to perform side effects.
async fn audit(
    host: &Host,
    actor: &str,
    operation: &str,
    target: &str,
    outcome: &str,
) -> HttpResult<()> {
    if let Some(dashboard) = &host.dashboard {
        dashboard
            .accounts
            .audit(actor, operation, target, outcome)
            .await
            .map_err(internal)?;
    }
    Ok(())
}

/// Records a control action and its result without persisting its request body.
pub(super) async fn audited<T>(
    host: &Host,
    actor: &str,
    operation: &str,
    target: &str,
    action: impl Future<Output = HttpResult<T>>,
) -> HttpResult<T> {
    audit(host, actor, operation, target, "attempt").await?;
    let result = action.await;
    let outcome = if result.is_ok() { "success" } else { "failed" };
    if let Err(error) = audit(host, actor, operation, target, outcome).await {
        tracing::error!(
            ?error,
            operation,
            "could not record deployment audit outcome"
        );
    }
    result
}

/// Audits experiment API operations whose handler status is returned inside a response.
pub(super) async fn audited_response(
    host: &Host,
    actor: &str,
    operation: &str,
    target: &str,
    action: impl Future<Output = HttpResult<Response>>,
) -> HttpResult<Response> {
    audit(host, actor, operation, target, "attempt").await?;
    let result = action.await;
    let outcome = if result
        .as_ref()
        .is_ok_and(|response| response.status().is_success())
    {
        "success"
    } else {
        "failed"
    };
    if let Err(error) = audit(host, actor, operation, target, outcome).await {
        tracing::error!(
            ?error,
            operation,
            "could not record experiment audit outcome"
        );
    }
    result
}

/// Prevents caching and framing of dashboard UI and account responses.
async fn response_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    headers.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    headers.insert("content-security-policy", HeaderValue::from_static(
        "default-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'",
    ));
    response
}

/// Serves the hosted dashboard shell without exposing account information.
async fn page(State(host): State<Arc<Host>>, request: Request) -> HttpResult<Response> {
    asset(
        &host,
        request,
        include_str!("dashboard.html"),
        "text/html; charset=utf-8",
    )
}

/// Serves the dashboard's own client script.
async fn javascript(State(host): State<Arc<Host>>, request: Request) -> HttpResult<Response> {
    asset(
        &host,
        request,
        include_str!("dashboard.js"),
        "text/javascript; charset=utf-8",
    )
}

/// Serves the dashboard's own stylesheet.
async fn stylesheet(State(host): State<Arc<Host>>, request: Request) -> HttpResult<Response> {
    asset(
        &host,
        request,
        include_str!("dashboard.css"),
        "text/css; charset=utf-8",
    )
}

/// Serves the shared Parlando icon on the administrator origin.
async fn parlando_mark(State(host): State<Arc<Host>>, request: Request) -> HttpResult<Response> {
    asset(
        &host,
        request,
        include_str!("../../brand/parlando-mark.svg"),
        "image/svg+xml",
    )
}

/// Serves the shared Parlando wordmark on the administrator origin.
async fn parlando_wordmark(
    State(host): State<Arc<Host>>,
    request: Request,
) -> HttpResult<Response> {
    asset(
        &host,
        request,
        include_str!("../../brand/parlando-wordmark.svg"),
        "image/svg+xml",
    )
}

/// Serves the shared Parlando color palette on the administrator origin.
async fn parlando_palette(State(host): State<Arc<Host>>, request: Request) -> HttpResult<Response> {
    asset(
        &host,
        request,
        include_str!("../../brand/palette.css"),
        "text/css; charset=utf-8",
    )
}

/// Restricts trusted assets to the configured administrator hostname.
fn asset(
    host: &Host,
    request: Request,
    body: &'static str,
    mime: &'static str,
) -> HttpResult<Response> {
    let (parts, _) = request.into_parts();
    admin(host, &parts)?;
    Ok(([(CONTENT_TYPE, mime)], body).into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SignIn {
    username: String,
    password: String,
}

/// Tells the administrator dashboard whether the first administrator account is still unclaimed.
async fn setup_status(State(host): State<Arc<Host>>, request: Request) -> HttpResult<Json<Value>> {
    let (parts, _) = request.into_parts();
    let dashboard = admin(&host, &parts)?;
    let available = dashboard.accounts.is_empty().await.map_err(internal)?;
    Ok(Json(json!({ "available": available })))
}

/// Creates the first administrator on the configured dashboard origin while the store is empty.
async fn setup(
    State(host): State<Arc<Host>>,
    request: Request,
) -> HttpResult<(StatusCode, Json<Account>)> {
    let (parts, body) = request.into_parts();
    let dashboard = admin(&host, &parts)?;
    dashboard.verify_origin(&parts.headers)?;
    let Json(input) = parse_json::<SignIn>(parts, body, &host).await?;
    let account = audited(
        &host,
        "first-admin-setup",
        "setup-account",
        "dashboard",
        async {
            dashboard
                .accounts
                .create_first_operator(&input.username, input.password)
                .await
                .map_err(account_error)?
                .ok_or_else(|| {
                    (
                        StatusCode::CONFLICT,
                        "The dashboard already has an account.".to_owned(),
                    )
                })
        },
    )
    .await?;
    Ok((StatusCode::CREATED, Json(account)))
}

/// Creates a browser session after checking origin and verifying the password.
async fn login(State(host): State<Arc<Host>>, request: Request) -> HttpResult<Response> {
    let (parts, body) = request.into_parts();
    let dashboard = admin(&host, &parts)?;
    dashboard.verify_origin(&parts.headers)?;
    let Json(input) = parse_json::<SignIn>(parts, body, &host).await?;
    let login = dashboard
        .accounts
        .login(&input.username, input.password)
        .await
        .map_err(account_error)?
        .ok_or_else(unauthorized)?;
    let cookie = dashboard.cookie(&login.token, SESSION_DURATION_SECONDS as u64)?;
    Ok(([(SET_COOKIE, cookie)], Json(session_json(&login.session))).into_response())
}

/// Destroys the current session after authentication and CSRF checking.
async fn logout(State(host): State<Arc<Host>>, request: Request) -> HttpResult<Response> {
    let (parts, _) = request.into_parts();
    let dashboard = admin(&host, &parts)?;
    dashboard.browser_session(&parts).await?;
    let token = dashboard
        .session_token(&parts.headers)
        .ok_or_else(unauthorized)?;
    dashboard.accounts.logout(token).await.map_err(internal)?;
    Ok((
        [(SET_COOKIE, dashboard.cookie("", 0)?)],
        StatusCode::NO_CONTENT,
    )
        .into_response())
}

/// Returns the authenticated identity and its CSRF token to trusted scripts.
async fn session(State(host): State<Arc<Host>>, request: Request) -> HttpResult<Json<Value>> {
    let (parts, _) = request.into_parts();
    let session = admin(&host, &parts)?.browser_session(&parts).await?;
    Ok(Json(session_json(&session)))
}

/// Exposes the identity without returning session credentials or password hashes.
fn session_json(session: &DashboardSession) -> Value {
    json!({"id": session.account.id, "username": session.account.username,
           "role": session.account.role, "csrf_token": session.csrf})
}

/// Lists the deployed games and their installed agents for a signed-in lab member.
/// A game disabled at startup appears as `{"disabled": {id, name, version, error}}`.
async fn index(State(host): State<Arc<Host>>, request: Request) -> HttpResult<Json<Value>> {
    let (parts, _) = request.into_parts();
    admin(&host, &parts)?.browser_session(&parts).await?;
    let slots: Vec<_> = host.games.read().await.values().cloned().collect();
    let mut games = Vec::with_capacity(slots.len());
    for slot in slots {
        let game = slot.read().await;
        let deployment = &game.deployment;
        games.push((
            deployment.game.clone(),
            json!({
                "id": deployment.game,
                "name": deployment.name,
                "version": deployment.version,
                "revision": deployment.revision,
                "agents": game.agents,
            }),
        ));
    }
    for (id, disabled) in host.disabled.read().await.iter() {
        games.push((id.clone(), json!({"disabled": disabled})));
    }
    games.sort_unstable_by(|left, right| left.0.cmp(&right.0));
    Ok(Json(json!({
        "games": games.into_iter().map(|(_, game)| game).collect::<Vec<_>>(),
    })))
}

/// Serves shared editor modules and startup catalogues only to signed-in lab members.
async fn template_asset(State(host): State<Arc<Host>>, RoutePath(name): RoutePath<String>, request: Request) -> HttpResult<Response> {
    let (parts, _) = request.into_parts();
    admin(&host, &parts)?.browser_session(&parts).await?;
    let body = match name.as_str() {
        "consent-summary.js" => format!("export default {};", serde_json::to_string(include_str!("../../templates/consent-summary.md")).map_err(internal)?),
        "templates.js" => include_str!("templates.js").to_owned(),
        "templates.css" => return Ok(([(CONTENT_TYPE, "text/css; charset=utf-8")], include_str!("templates.css")).into_response()),
        "consent-config.js" => include_str!("../app/consent_config.mjs").to_owned(),
        "imprint-config.js" => include_str!("../app/imprint_config.mjs").to_owned(),
        "privacy-notice-config.js" => include_str!("../app/privacy_notice_config.mjs").to_owned(),
        "document-markdown.js" => include_str!("../app/document_markdown.mjs").to_owned(),
        "consent-templates.js" => format!("export default {};", serde_json::to_string(crate::consent_templates::catalogue()).map_err(internal)?),
        "imprint-templates.js" => format!("export default {};", serde_json::to_string(crate::imprint_templates::catalogue()).map_err(internal)?),
        "privacy-notice-templates.js" => format!("export default {};", serde_json::to_string(crate::privacy_notice_templates::catalogue()).map_err(internal)?),
        _ => return Err(not_found()),
    };
    Ok(([(CONTENT_TYPE, "text/javascript; charset=utf-8")], body).into_response())
}

/// Lists reusable drafts independently of deployed games and experiment configuration.
async fn list_document_templates(State(host): State<Arc<Host>>, request: Request) -> HttpResult<Json<Value>> {
    let (parts, _) = request.into_parts();
    let dashboard = admin(&host, &parts)?;
    dashboard.browser_session(&parts).await?;
    Ok(Json(json!({"templates": dashboard.accounts.document_templates().await.map_err(internal)?})))
}

/// Supplies an optional existing identity and expected revision for a library save.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveDocumentTemplate {
    id: Option<i64>,
    expected_revision: i64,
    name: String,
    documents: super::accounts::TemplateDocuments,
}

/// Saves shared drafts after authentication/CSRF checks without publishing experiment pages.
async fn save_document_template(State(host): State<Arc<Host>>, request: Request) -> HttpResult<Json<Value>> {
    let (parts, body) = request.into_parts();
    let dashboard = admin(&host, &parts)?;
    dashboard.browser_session(&parts).await?;
    let Json(input) = parse_json::<SaveDocumentTemplate>(parts, body, &host).await?;
    let name = input.name.trim();
    if name.is_empty() || name.chars().count() > 200 {
        return Err(bad_request("Template name must contain 1 to 200 characters"));
    }
    let saved = dashboard.accounts.save_document_template(input.id, input.expected_revision, name, input.documents)
        .await.map_err(internal)?.ok_or_else(|| (StatusCode::CONFLICT, "Template changed. Reload it before saving.".to_owned()))?;
    Ok(Json(serde_json::to_value(saved).map_err(internal)?))
}

/// Names the revision the page last loaded, so deletion cannot discard unseen edits.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeleteDocumentTemplate {
    expected_revision: i64,
}

/// Permanently removes a shared draft after authentication/CSRF checks. Experiments that
/// applied it keep their own document copies; a missing or changed template answers 409.
async fn delete_document_template(
    State(host): State<Arc<Host>>,
    RoutePath(id): RoutePath<i64>,
    request: Request,
) -> HttpResult<StatusCode> {
    let (parts, body) = request.into_parts();
    let dashboard = admin(&host, &parts)?;
    dashboard.browser_session(&parts).await?;
    let Json(input) = parse_json::<DeleteDocumentTemplate>(parts, body, &host).await?;
    if dashboard.accounts.delete_document_template(id, input.expected_revision).await.map_err(internal)? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err((StatusCode::CONFLICT, "Template changed or was already deleted. Reload it first.".to_owned()))
    }
}

/// Requires a signed-in operator to administer host accounts.
async fn operator<'a>(host: &'a Host, parts: &Parts) -> HttpResult<(&'a Dashboard, String)> {
    let dashboard = admin(host, parts)?;
    let session = dashboard.browser_session(parts).await?;
    if session.account.role != "operator" {
        return Err(forbidden("Administrator role required"));
    }
    Ok((dashboard, actor_name(&session)))
}

/// Returns account status to the operator.
async fn list_accounts(State(host): State<Arc<Host>>, request: Request) -> HttpResult<Json<Value>> {
    let (parts, _) = request.into_parts();
    let (dashboard, _) = operator(&host, &parts).await?;
    Ok(Json(
        json!({"accounts": dashboard.accounts.list().await.map_err(internal)?}),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewAccount {
    username: String,
    password: String,
    role: Option<String>,
}

/// Provisions an individually named experimenter or operator account.
async fn create_account(State(host): State<Arc<Host>>, request: Request) -> HttpResult<Response> {
    let (parts, body) = request.into_parts();
    let (dashboard, actor) = operator(&host, &parts).await?;
    let Json(input) = parse_json::<NewAccount>(parts, body, &host).await?;
    let target = input.username.clone();
    let account = audited(&host, &actor, "create-account", &target, async {
        dashboard
            .accounts
            .create(
                &input.username,
                input.password,
                input.role.as_deref().unwrap_or("experimenter"),
            )
            .await
            .map_err(account_error)
    })
    .await?;
    Ok((StatusCode::CREATED, Json(account)).into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AccountChange {
    password: Option<String>,
    disabled: Option<bool>,
}

/// Resets a password or disables an account, revoking its sessions.
async fn change_account(
    State(host): State<Arc<Host>>,
    RoutePath(id): RoutePath<i64>,
    request: Request,
) -> HttpResult<StatusCode> {
    let (parts, body) = request.into_parts();
    let (dashboard, actor) = operator(&host, &parts).await?;
    let Json(input) = parse_json::<AccountChange>(parts, body, &host).await?;
    let target = id.to_string();
    match (input.password, input.disabled) {
        (Some(password), None) => {
            audited(&host, &actor, "reset-password", &target, async {
                if dashboard
                    .accounts
                    .reset_password(id, password)
                    .await
                    .map_err(account_error)?
                {
                    Ok(())
                } else {
                    Err(not_found())
                }
            })
            .await?
        }
        (None, Some(true)) => {
            audited(&host, &actor, "disable-account", &target, async {
                if dashboard
                    .accounts
                    .disable(id)
                    .await
                    .map_err(account_error)?
                {
                    Ok(())
                } else {
                    Err(not_found())
                }
            })
            .await?
        }
        _ => return Err(bad_request("Supply a password or disabled: true")),
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Lists recent host changes without revealing credentials or participant payloads.
async fn audit_events(State(host): State<Arc<Host>>, request: Request) -> HttpResult<Json<Value>> {
    let (parts, _) = request.into_parts();
    let (dashboard, _) = operator(&host, &parts).await?;
    Ok(Json(
        json!({"events": dashboard.accounts.events().await.map_err(internal)?}),
    ))
}

/// Parses authenticated management JSON with Axum's body limit and safe diagnostics.
async fn parse_json<T: serde::de::DeserializeOwned>(
    parts: Parts,
    body: axum::body::Body,
    host: &Arc<Host>,
) -> HttpResult<Json<T>> {
    use axum::extract::FromRequest;
    Json::from_request(Request::from_parts(parts, body), host)
        .await
        .map_err(|error| {
            (
                error.status(),
                "Invalid or oversized management request".into(),
            )
        })
}

/// Maps an expected account validation error without exposing database internals.
fn account_error(error: anyhow::Error) -> (StatusCode, String) {
    if error.is::<PasswordWorkBusy>() {
        (
            StatusCode::TOO_MANY_REQUESTS,
            "Password service is busy; retry shortly".into(),
        )
    } else if error.is::<AccountInputError>() {
        bad_request(error)
    } else {
        internal(error)
    }
}

/// Signals a missing or invalid authentication credential.
fn unauthorized() -> (StatusCode, String) {
    (
        StatusCode::UNAUTHORIZED,
        "Authentication required or invalid credentials".into(),
    )
}

/// Signals that an authenticated request failed an authority check.
fn forbidden(message: &str) -> (StatusCode, String) {
    (StatusCode::FORBIDDEN, message.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The library uses host authentication/CSRF and accepts document-sized drafts without a game.
    #[tokio::test]
    async fn document_template_routes_require_session_and_csrf() {
        use axum::body::{to_bytes, Body};
        use tower::ServiceExt;
        let directory = tempfile::tempdir().unwrap();
        let dashboard = Dashboard::open(directory.path(), "http://127.0.0.1:8000", "http://localhost:8001").await.unwrap();
        dashboard.accounts.create("researcher", "long-test-password".into(), "experimenter").await.unwrap();
        let login = dashboard.accounts.login("researcher", "long-test-password".into()).await.unwrap().unwrap();
        let cookie = format!("{}={}", dashboard.cookie_name, login.token);
        let host = Arc::new(Host {
            wasm_metering: crate::deployment::WasmMetering::Fuel,
            store: directory.path().to_owned(), public_url: "http://127.0.0.1:8000".into(),
            dashboard: Some(dashboard), games: tokio::sync::RwLock::new(std::collections::HashMap::new()),
            disabled: tokio::sync::RwLock::new(std::collections::BTreeMap::new()),
            publication_lock: tokio::sync::Mutex::new(()), uploads: Arc::new(tokio::sync::Semaphore::new(2)),
            _store_lock: std::fs::File::create(directory.path().join("lock")).unwrap(),
        });
        let router = routes().with_state(host);
        let unauthenticated = router.clone().oneshot(Request::builder().uri("/api/hosting/templates").header(HOST, "localhost:8001").body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(unauthenticated.status(), StatusCode::UNAUTHORIZED);
        let payload = json!({"id": null, "expected_revision": 0, "name": "Reusable", "documents": {"imprint": {"country": "DE", "text": "x".repeat(20000)}}});
        for (csrf, expected) in [("wrong", StatusCode::FORBIDDEN), (login.session.csrf.as_str(), StatusCode::OK)] {
            let response = router.clone().oneshot(Request::builder().method(Method::POST).uri("/api/hosting/templates")
                .header(HOST, "localhost:8001").header(ORIGIN, "http://localhost:8001").header(COOKIE, &cookie)
                .header("x-csrf-token", csrf).header(CONTENT_TYPE, "application/json")
                .body(Body::from(payload.to_string())).unwrap()).await.unwrap();
            assert_eq!(response.status(), expected);
        }
        let response = router.clone().oneshot(Request::builder().uri("/api/hosting/templates").header(HOST, "localhost:8001").header(COOKIE, &cookie).body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let value: Value = serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap()).unwrap();
        assert_eq!(value["templates"][0]["name"], "Reusable");
        let id = value["templates"][0]["id"].as_i64().unwrap();
        let remove = |csrf: &str, revision: i64| Request::builder().method(Method::DELETE).uri(format!("/api/hosting/templates/{id}"))
            .header(HOST, "localhost:8001").header(ORIGIN, "http://localhost:8001").header(COOKIE, &cookie)
            .header("x-csrf-token", csrf).header(CONTENT_TYPE, "application/json")
            .body(Body::from(json!({"expected_revision": revision}).to_string())).unwrap();
        for (csrf, revision, expected) in [("wrong", 1, StatusCode::FORBIDDEN), (login.session.csrf.as_str(), 2, StatusCode::CONFLICT), (login.session.csrf.as_str(), 1, StatusCode::NO_CONTENT)] {
            assert_eq!(router.clone().oneshot(remove(csrf, revision)).await.unwrap().status(), expected);
        }
    }

    /// Checks port isolation and compatibility with default-port cookies.
    #[test]
    fn session_cookie_names_isolate_dashboard_ports() {
        let name = |origin| session_cookie_name(&reqwest::Url::parse(origin).unwrap());
        assert_ne!(name("http://localhost:3000"), name("http://localhost:3001"));
        assert_eq!(name("http://localhost:3000"), name("http://LOCALHOST:3000"));
        assert_eq!(name("http://localhost:80"), "parlando_host");
        assert_eq!(name("https://lab.example:443"), "__Host-parlando_host");
        assert!(name("https://lab.example:8443").starts_with("__Host-parlando_host_"));
    }

    /// Builds the request head that a browser holding `token` would send.
    fn browser_request(
        dashboard: &Dashboard,
        method: Method,
        token: &str,
        headers: &[(&str, &str)],
    ) -> Parts {
        let mut request = axum::http::Request::builder()
            .method(method)
            .uri("/api/accounts")
            .header(COOKIE, format!("{}={token}", dashboard.cookie_name));
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        request.body(()).unwrap().into_parts().0
    }

    /// A signed-in browser needs the session's CSRF token and the dashboard origin to change
    /// state; reading needs neither.
    #[tokio::test]
    async fn browser_mutations_require_the_dashboard_origin_and_the_sessions_csrf_token() {
        let directory = tempfile::tempdir().unwrap();
        let origin = "http://localhost:3000";
        let dashboard = Dashboard::open(directory.path(), origin, origin)
            .await
            .unwrap();
        dashboard
            .accounts
            .create("adelaide", "adelaide-password".into(), "operator")
            .await
            .unwrap();
        let login = dashboard
            .accounts
            .login("adelaide", "adelaide-password".into())
            .await
            .unwrap()
            .unwrap();
        let csrf = login.session.csrf.as_str();

        let read = browser_request(&dashboard, Method::GET, &login.token, &[]);
        assert!(dashboard.browser_session(&read).await.is_ok());
        let valid = browser_request(
            &dashboard,
            Method::POST,
            &login.token,
            &[("origin", origin), ("x-csrf-token", csrf)],
        );
        assert!(dashboard.browser_session(&valid).await.is_ok(), "control");

        for (label, headers, message) in [
            (
                "missing CSRF token",
                vec![("origin", origin)],
                "Invalid CSRF token",
            ),
            (
                "another session's CSRF token",
                vec![("origin", origin), ("x-csrf-token", "someone-elses")],
                "Invalid CSRF token",
            ),
            (
                "foreign origin",
                vec![("origin", "https://evil.example"), ("x-csrf-token", csrf)],
                "Invalid administrator origin",
            ),
            (
                "missing origin",
                vec![("x-csrf-token", csrf)],
                "Invalid administrator origin",
            ),
        ] {
            let parts = browser_request(&dashboard, Method::POST, &login.token, &headers);
            let Err((status, body)) = dashboard.browser_session(&parts).await else {
                panic!("{label}: the request was accepted");
            };
            assert_eq!(
                (status, body.as_str()),
                (StatusCode::FORBIDDEN, message),
                "{label}"
            );
        }
    }
}
