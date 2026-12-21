//! Axum HTTP router for Orianna Hub:
//! - Public / meta endpoints (health, remote `league-servers.json`, `/api/v1/shares/{token}`)
//! - Invite-based account auth (HttpOnly cookie sessions + Scoped PATs)
//! - Desktop sync & Web Portal `HubHttpProvider` endpoints
//! - AstrBot (`小乐`) internal bot API with per-group privacy enforcement

use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use orianna_core::{
    analyze_laning_phase, analyze_match_timeline_bundle, analyze_objective_fights,
    analyze_player_pacing, analyze_timeline_overview, analyze_turning_points, describe_schema,
    parse_sgp_game_summary, parse_sgp_timeline, validate_plugin_config, CoreError, GlobalFilters,
    MatchBundle, MatchListFilter, OriannaDb, PlayerQueryInput, PluginConfig, PluginDataQuery,
    PluginFilters, TimelineSummary,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::services::{ServeDir, ServeFile};

use crate::auth::{extract_cookie, SESSION_COOKIE_NAME};
use crate::config::{HubConfig, RegistrationMode};
use crate::hub_db::{now_unix, AuthIdentity, BotIdentity, HubDb, LivePresenceRecord};

const EMBEDDED_SERVERS_JSON: &str = include_str!("../../../src/assets/league-servers.json");

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<HubConfig>,
    pub matches_db: Arc<OriannaDb>,
    pub hub_db: Arc<HubDb>,
}

#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub message: String,
}

impl ApiError {
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: msg.into(),
        }
    }
    pub fn unauthorized(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            message: msg.into(),
        }
    }
    pub fn forbidden(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            message: msg.into(),
        }
    }
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: msg.into(),
        }
    }
    pub fn internal(msg: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: msg.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message }))).into_response()
    }
}

type ApiResult<T> = Result<T, ApiError>;

fn resolve_user_auth(
    state: &AppState,
    headers: &HeaderMap,
    required_scope: Option<&str>,
) -> ApiResult<AuthIdentity> {
    if let Some(auth_hdr) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) {
        if let Some(raw_token) = auth_hdr.strip_prefix("Bearer ").map(str::trim) {
            if !raw_token.is_empty() {
                let ident = state
                    .hub_db
                    .resolve_pat(raw_token)
                    .map_err(ApiError::internal)?
                    .ok_or_else(|| ApiError::unauthorized("无效或已吊销的 PAT 令牌"))?;
                if let Some(scope) = required_scope {
                    if !ident.scopes.contains(scope) {
                        return Err(ApiError::forbidden(format!(
                            "当前令牌缺少所需权限范围: {}",
                            scope
                        )));
                    }
                }
                return Ok(ident);
            }
        }
    }

    if let Some(cookie_hdr) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) {
        if let Some(raw_sess) = extract_cookie(cookie_hdr, SESSION_COOKIE_NAME) {
            if let Some(ident) = state
                .hub_db
                .resolve_session(&raw_sess)
                .map_err(ApiError::internal)?
            {
                return Ok(ident);
            }
        }
    }

    Err(ApiError::unauthorized("未登录或认证已失效"))
}

fn resolve_bot_auth(
    state: &AppState,
    headers: &HeaderMap,
    group_id: Option<&str>,
) -> ApiResult<BotIdentity> {
    let raw = headers
        .get("x-bot-token")
        .and_then(|v| v.to_str().ok())
        .or_else(|| {
            headers
                .get(header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.strip_prefix("Bearer "))
        })
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ApiError::unauthorized("缺少机器人鉴权令牌"))?;

    let bot = state
        .hub_db
        .resolve_bot_token(raw)
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::unauthorized("无效的机器人令牌"))?;

    if let Some(gid) = group_id {
        if !bot.can_access_group(gid) {
            return Err(ApiError::forbidden("该机器人令牌无权访问此 QQ 群"));
        }
    }
    Ok(bot)
}

fn session_cookie_header(token: &str, secure: bool, max_age_secs: i64) -> HeaderValue {
    let secure_flag = if secure { "; Secure" } else { "" };
    let val = format!(
        "{}={}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}{}",
        SESSION_COOKIE_NAME, token, max_age_secs, secure_flag
    );
    HeaderValue::from_str(&val).unwrap()
}

pub fn build_router(state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(health))
        .route("/meta/servers", get(meta_servers))
        .route("/shares/{token}", get(get_public_share))
        .route("/auth/status", get(auth_status))
        .route("/auth/register", post(auth_register))
        .route("/auth/login", post(auth_login))
        .route("/auth/logout", post(auth_logout))
        .route("/me", get(get_me))
        .route("/me/pats", post(create_pat))
        .route("/me/pats/{id}", delete(revoke_pat))
        .route("/me/bindings", post(upsert_user_binding))
        .route("/me/bindings/{id}", delete(delete_user_binding))
        .route("/ingest/sgp", post(ingest_sgp))
        .route("/ingest/timeline", post(ingest_timeline))
        .route("/ingest/live", post(ingest_live))
        .route("/query/plugin", post(run_plugin_query))
        .route("/plugins/validate", post(validate_plugin))
        .route("/matches", get(query_matches))
        .route("/matches/count", post(count_matches))
        .route("/matches/{platform_id}/{game_id}", get(get_match_detail))
        .route("/matches/{platform_id}/{game_id}/timeline", get(has_timeline))
        .route(
            "/matches/{platform_id}/{game_id}/timeline/analysis",
            get(get_match_timeline_analysis),
        )
        .route("/synergy/{puuid}", get(get_synergy))
        .route("/players", get(list_players))
        .route("/stats", get(get_stats))
        .route("/plugins", get(list_cloud_plugins).post(save_cloud_plugin))
        .route("/plugins/{plugin_id}", delete(delete_cloud_plugin))
        .route("/shares", post(create_share))
        .route("/bot/schema", get(bot_schema))
        .route("/bot/bind", post(bot_bind))
        .route("/bot/privacy", post(bot_privacy))
        .route("/bot/group/{group_id}/members", get(bot_group_members))
        .route("/bot/group/{group_id}/recent", get(bot_group_recent))
        .route(
            "/bot/group/{group_id}/match/{platform_id}/{game_id}",
            get(bot_group_match_detail),
        )
        .route(
            "/bot/group/{group_id}/match/{platform_id}/{game_id}/timeline/{slice}",
            get(bot_group_match_timeline_slice),
        )
        .route("/bot/group/{group_id}/synergy", get(bot_group_synergy))
        .route("/bot/group/{group_id}/compare", post(bot_group_compare))
        .route("/bot/group/{group_id}/craft-plugin", post(bot_craft_plugin))
        .route("/bot/group/{group_id}/query", post(bot_group_query))
        .route("/bot/group/{group_id}/live", get(bot_group_live))
        .route("/bot/group/{group_id}/weekly", get(bot_group_weekly))
        .route("/bot/events/pending", get(bot_pending_events))
        .route("/bot/events/{id}/ack", post(bot_ack_event));

    // Safe stateless CORS for Tauri Desktop PAT Bearer calls against any self-hosted Hub;
    // intentionally does NOT set allow_credentials so cross-origin cookies are never sent.
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET, Method::POST, Method::DELETE, Method::OPTIONS])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE]);

    let mut app = Router::new()
        .nest("/api/v1", api)
        .layer(cors)
        .layer(RequestBodyLimitLayer::new(16 * 1024 * 1024))
        .with_state(state.clone());

    let web_dir = state.config.web_dir.clone();
    if web_dir.is_dir() {
        let index_file = web_dir.join("index.html");
        let serve = ServeDir::new(web_dir).not_found_service(ServeFile::new(index_file));
        app = app.fallback_service(serve);
    }

    app
}

async fn health(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let stats = state
        .matches_db
        .get_db_stats()
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(json!({
        "ok": true,
        "version": env!("CARGO_PKG_VERSION"),
        "stats": stats,
    })))
}

async fn meta_servers(State(state): State<AppState>) -> ApiResult<Response> {
    let custom_path = state.config.data_dir.join("league-servers.json");
    let body = if custom_path.is_file() {
        std::fs::read_to_string(&custom_path).unwrap_or_else(|_| EMBEDDED_SERVERS_JSON.to_string())
    } else {
        EMBEDDED_SERVERS_JSON.to_string()
    };
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/json; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=300"),
        ],
        body,
    )
        .into_response())
}

async fn get_public_share(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> ApiResult<Response> {
    let share = state
        .hub_db
        .get_share(&token)
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found("分享内容不存在或已过期"))?;

    let mut resp = Json(share).into_response();
    let hdrs = resp.headers_mut();
    hdrs.insert("x-robots-tag", HeaderValue::from_static("noindex, nofollow"));
    hdrs.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    hdrs.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    hdrs.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-cache"));
    Ok(resp)
}

async fn auth_status(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let reg_mode = match state.config.registration_mode {
        RegistrationMode::Invite => "invite",
        RegistrationMode::Open => "open",
        RegistrationMode::Closed => "closed",
    };
    let user = resolve_user_auth(&state, &headers, None).ok().map(|i| i.user);
    Ok(Json(json!({
        "registrationMode": reg_mode,
        "authenticated": user.is_some(),
        "user": user,
        "publicBaseUrl": state.config.public_base_url,
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RegisterReq {
    username: String,
    password: String,
    invite_code: Option<String>,
}

async fn auth_register(
    State(state): State<AppState>,
    Json(req): Json<RegisterReq>,
) -> ApiResult<Response> {
    if state.config.registration_mode == RegistrationMode::Closed {
        return Err(ApiError::forbidden("当前实例已关闭自助注册"));
    }
    let require_invite = state.config.registration_mode == RegistrationMode::Invite;
    let user = state
        .hub_db
        .register_with_optional_invite(
            &req.username,
            &req.password,
            req.invite_code.as_deref(),
            require_invite,
            state.config.max_users,
        )
        .map_err(ApiError::bad_request)?;

    let session_tok = state
        .hub_db
        .create_session(&user.id, 30)
        .map_err(ApiError::internal)?;

    let mut resp = (StatusCode::CREATED, Json(json!({ "user": user }))).into_response();
    resp.headers_mut().insert(
        header::SET_COOKIE,
        session_cookie_header(&session_tok, state.config.cookie_secure, 30 * 86400),
    );
    Ok(resp)
}

#[derive(Deserialize)]
struct LoginReq {
    username: String,
    password: String,
}

async fn auth_login(
    State(state): State<AppState>,
    Json(req): Json<LoginReq>,
) -> ApiResult<Response> {
    let user = state
        .hub_db
        .authenticate_password(&req.username, &req.password)
        .map_err(ApiError::unauthorized)?;
    let session_tok = state
        .hub_db
        .create_session(&user.id, 30)
        .map_err(ApiError::internal)?;

    let mut resp = Json(json!({ "user": user })).into_response();
    resp.headers_mut().insert(
        header::SET_COOKIE,
        session_cookie_header(&session_tok, state.config.cookie_secure, 30 * 86400),
    );
    Ok(resp)
}

async fn auth_logout(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    if let Some(cookie_hdr) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) {
        if let Some(raw_sess) = extract_cookie(cookie_hdr, SESSION_COOKIE_NAME) {
            let _ = state.hub_db.delete_session(&raw_sess);
        }
    }
    let mut resp = Json(json!({ "ok": true })).into_response();
    resp.headers_mut().insert(
        header::SET_COOKIE,
        session_cookie_header("", state.config.cookie_secure, 0),
    );
    Ok(resp)
}

async fn get_me(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let ident = resolve_user_auth(&state, &headers, None)?;
    let pats = state
        .hub_db
        .list_pats(&ident.user.id)
        .map_err(ApiError::internal)?;
    let bindings = state
        .hub_db
        .list_user_bindings(&ident.user.id)
        .map_err(ApiError::internal)?;
    Ok(Json(json!({
        "user": ident.user,
        "pats": pats,
        "bindings": bindings,
    })))
}

#[derive(Deserialize)]
struct CreatePatReq {
    name: String,
    #[serde(default)]
    scopes: Vec<String>,
}

async fn create_pat(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreatePatReq>,
) -> ApiResult<Json<Value>> {
    let ident = resolve_user_auth(&state, &headers, Some("account:manage"))?;
    let (token, summary) = state
        .hub_db
        .create_pat(&ident.user.id, &req.name, &req.scopes)
        .map_err(ApiError::bad_request)?;
    Ok(Json(json!({ "token": token, "pat": summary })))
}

async fn revoke_pat(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let ident = resolve_user_auth(&state, &headers, Some("account:manage"))?;
    let revoked = state
        .hub_db
        .revoke_pat(&ident.user.id, &id)
        .map_err(ApiError::internal)?;
    Ok(Json(json!({ "revoked": revoked })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpsertBindingReq {
    puuid: String,
    #[serde(default)]
    platform_id: String,
    #[serde(default)]
    game_name: String,
    #[serde(default)]
    tag_line: String,
    #[serde(default)]
    profile_icon_id: i64,
    qq_openid: Option<String>,
    qq_group_id: Option<String>,
    #[serde(default = "default_true")]
    share_to_group: bool,
}

fn default_true() -> bool {
    true
}

async fn upsert_user_binding(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UpsertBindingReq>,
) -> ApiResult<Json<Value>> {
    let ident = resolve_user_auth(&state, &headers, None)?;
    if req.puuid.trim().is_empty() {
        return Err(ApiError::bad_request("puuid 不能为空"));
    }
    let binding = state
        .hub_db
        .upsert_binding(
            Some(&ident.user.id),
            req.qq_openid.as_deref(),
            req.qq_group_id.as_deref(),
            req.puuid.trim(),
            &req.platform_id,
            &req.game_name,
            &req.tag_line,
            req.profile_icon_id,
            req.share_to_group,
            "web",
        )
        .map_err(ApiError::bad_request)?;
    Ok(Json(json!({ "binding": binding })))
}

async fn delete_user_binding(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let ident = resolve_user_auth(&state, &headers, None)?;
    let deleted = state
        .hub_db
        .delete_user_binding(&ident.user.id, &id)
        .map_err(ApiError::internal)?;
    Ok(Json(json!({ "deleted": deleted })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IngestSgpReq {
    #[serde(default)]
    platform_hint: String,
    #[serde(default)]
    games: Vec<Value>,
    #[serde(default)]
    bundles: Vec<MatchBundle>,
}

async fn ingest_sgp(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<IngestSgpReq>,
) -> ApiResult<Json<Value>> {
    let _ident = resolve_user_auth(&state, &headers, Some("ingest:write"))?;

    let mut all_bundles = req.bundles;
    for raw in &req.games {
        if let Ok(bundle) = parse_sgp_game_summary(raw, &req.platform_hint) {
            all_bundles.push(bundle);
        }
    }

    let stats = state
        .matches_db
        .upsert_matches(&all_bundles)
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let recent_cutoff_ms = (now_unix() - 6 * 3600) * 1000;
    let mut squad_events = 0usize;
    for bundle in &all_bundles {
        if bundle.match_info.game_creation >= recent_cutoff_ms {
            let puuids: Vec<String> = bundle.participants.iter().map(|p| p.puuid.clone()).collect();
            if let Ok(n) = state.hub_db.detect_and_enqueue_squad_events(
                &bundle.match_info.platform_id,
                bundle.match_info.game_id,
                &puuids,
                state.config.squad_debounce_secs,
            ) {
                squad_events += n;
            }
        }
    }

    Ok(Json(json!({
        "stats": stats,
        "squadEventsQueued": squad_events,
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IngestTimelineReq {
    platform_id: String,
    game_id: i64,
    timeline: Option<Value>,
    summary: Option<TimelineSummary>,
}

async fn ingest_timeline(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<IngestTimelineReq>,
) -> ApiResult<Json<Value>> {
    let _ident = resolve_user_auth(&state, &headers, Some("ingest:write"))?;
    let summary = if let Some(s) = req.summary {
        s
    } else if let Some(raw) = req.timeline {
        parse_sgp_timeline(&raw).map_err(|e| ApiError::bad_request(e.to_string()))?
    } else {
        return Err(ApiError::bad_request("缺少 timeline 或 summary"));
    };

    state
        .matches_db
        .upsert_timeline(&req.platform_id, req.game_id, &summary)
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IngestLiveReq {
    puuid: String,
    #[serde(default)]
    platform_id: String,
    #[serde(default)]
    game_name: String,
    #[serde(default)]
    champion_id: i64,
    #[serde(default)]
    champion_name: String,
    #[serde(default)]
    game_mode: String,
    #[serde(default)]
    queue_id: i64,
    #[serde(default)]
    kills: i64,
    #[serde(default)]
    deaths: i64,
    #[serde(default)]
    assists: i64,
    #[serde(default)]
    game_time_sec: i64,
    #[serde(default = "default_in_progress")]
    state: String,
    #[serde(default = "default_live_ttl")]
    ttl_seconds: i64,
}

fn default_in_progress() -> String {
    "InProgress".into()
}
fn default_live_ttl() -> i64 {
    90
}

async fn ingest_live(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<IngestLiveReq>,
) -> ApiResult<Json<Value>> {
    let _ident = resolve_user_auth(&state, &headers, Some("ingest:write"))?;
    if req.puuid.trim().is_empty() {
        return Err(ApiError::bad_request("puuid 不能为空"));
    }
    let now = now_unix();
    let rec = LivePresenceRecord {
        puuid: req.puuid.trim().to_string(),
        platform_id: req.platform_id,
        game_name: req.game_name,
        champion_id: req.champion_id,
        champion_name: req.champion_name,
        game_mode: req.game_mode,
        queue_id: req.queue_id,
        kills: req.kills,
        deaths: req.deaths,
        assists: req.assists,
        game_time_sec: req.game_time_sec,
        state: req.state,
        updated_at: now,
        expires_at: now + req.ttl_seconds.clamp(15, 300),
    };
    state
        .hub_db
        .upsert_live_presence(&rec)
        .map_err(ApiError::internal)?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RunPluginReq {
    query: PluginDataQuery,
    players: Vec<PlayerQueryInput>,
    global_filters: Option<GlobalFilters>,
}

async fn run_plugin_query(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<RunPluginReq>,
) -> ApiResult<Json<Value>> {
    let _ident = resolve_user_auth(&state, &headers, Some("stats:read"))?;
    let datasets = state
        .matches_db
        .run_plugin_query(&req.query, &req.players, req.global_filters.as_ref())
        .map_err(|e| ApiError::bad_request(e.to_string()))?;
    Ok(Json(json!(datasets)))
}

async fn validate_plugin(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(config): Json<PluginConfig>,
) -> ApiResult<Json<Value>> {
    let _ident = resolve_user_auth(&state, &headers, None)?;
    let report = validate_plugin_config(&config);
    Ok(Json(json!(report)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MatchQueryParams {
    puuid: String,
    queue_id: Option<i64>,
    position: Option<String>,
    champion_id: Option<i64>,
    #[serde(default = "default_page")]
    page: u32,
    #[serde(default = "default_page_size")]
    page_size: u32,
}

fn default_page() -> u32 {
    1
}
fn default_page_size() -> u32 {
    20
}

async fn query_matches(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<MatchQueryParams>,
) -> ApiResult<Json<Value>> {
    let _ident = resolve_user_auth(&state, &headers, Some("stats:read"))?;
    let page = state
        .matches_db
        .query_matches(&MatchListFilter {
            puuid: q.puuid,
            queue_id: q.queue_id,
            position: q.position,
            champion_id: q.champion_id,
            page: q.page,
            page_size: q.page_size,
        })
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(json!(page)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CountMatchesReq {
    puuid: String,
    filters: Option<PluginFilters>,
}

async fn count_matches(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CountMatchesReq>,
) -> ApiResult<Json<Value>> {
    let _ident = resolve_user_auth(&state, &headers, Some("stats:read"))?;
    let count = state
        .matches_db
        .count_matches_matching(&req.puuid, req.filters.as_ref())
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(json!({ "count": count })))
}

async fn get_match_detail(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((platform_id, game_id)): Path<(String, i64)>,
) -> ApiResult<Json<Value>> {
    let _ident = resolve_user_auth(&state, &headers, Some("stats:read"))?;
    let detail = state
        .matches_db
        .get_match_detail(&platform_id, game_id)
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(json!(detail)))
}

async fn has_timeline(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((platform_id, game_id)): Path<(String, i64)>,
) -> ApiResult<Json<Value>> {
    let _ident = resolve_user_auth(&state, &headers, Some("stats:read"))?;
    let exists = state
        .matches_db
        .has_timeline(&platform_id, game_id)
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(json!({ "exists": exists })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TimelineAnalysisParams {
    puuid: Option<String>,
}

async fn get_match_timeline_analysis(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((platform_id, game_id)): Path<(String, i64)>,
    Query(q): Query<TimelineAnalysisParams>,
) -> ApiResult<Json<Value>> {
    let _ident = resolve_user_auth(&state, &headers, Some("stats:read"))?;
    let detail = state
        .matches_db
        .get_match_detail(&platform_id, game_id)
        .map_err(|e| ApiError::internal(e.to_string()))?;
    let bundle = detail.and_then(|d| analyze_match_timeline_bundle(&d, q.puuid.as_deref()));
    Ok(Json(json!(bundle)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SynergyParams {
    #[serde(default = "default_synergy_limit")]
    limit_games: u32,
    #[serde(default = "default_min_together")]
    min_together: u32,
}

fn default_synergy_limit() -> u32 {
    100
}
fn default_min_together() -> u32 {
    2
}

async fn get_synergy(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(puuid): Path<String>,
    Query(q): Query<SynergyParams>,
) -> ApiResult<Json<Value>> {
    let _ident = resolve_user_auth(&state, &headers, Some("stats:read"))?;
    let rows = state
        .matches_db
        .get_squad_synergy(&puuid, q.limit_games, q.min_together)
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(json!(rows)))
}

async fn list_players(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let _ident = resolve_user_auth(&state, &headers, Some("stats:read"))?;
    let players = state
        .matches_db
        .list_players(200)
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(json!(players)))
}

async fn get_stats(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let _ident = resolve_user_auth(&state, &headers, Some("stats:read"))?;
    let stats = state
        .matches_db
        .get_db_stats()
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(json!(stats)))
}

async fn list_cloud_plugins(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let ident = resolve_user_auth(&state, &headers, Some("plugins:sync"))?;
    let plugins = state
        .hub_db
        .list_cloud_plugins(&ident.user.id)
        .map_err(ApiError::internal)?;
    Ok(Json(json!(plugins)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveCloudPluginReq {
    config: PluginConfig,
    #[serde(default)]
    is_public: bool,
}

async fn save_cloud_plugin(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SaveCloudPluginReq>,
) -> ApiResult<Json<Value>> {
    let ident = resolve_user_auth(&state, &headers, Some("plugins:sync"))?;
    let report = validate_plugin_config(&req.config);
    if !report.valid {
        return Err(ApiError::bad_request(format!(
            "插件未通过安全校验: {}",
            report.errors.join("; ")
        )));
    }
    let plugin_id = req
        .config
        .manifest
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let name = req
        .config
        .manifest
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or(&plugin_id)
        .to_string();
    let desc = req
        .config
        .manifest
        .get("description")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let raw_val = serde_json::to_value(&req.config).map_err(|e| ApiError::internal(e.to_string()))?;

    let saved = state
        .hub_db
        .upsert_cloud_plugin(
            &ident.user.id,
            &plugin_id,
            &name,
            &desc,
            &raw_val,
            req.is_public,
        )
        .map_err(ApiError::internal)?;
    Ok(Json(json!({ "plugin": saved })))
}

async fn delete_cloud_plugin(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(plugin_id): Path<String>,
) -> ApiResult<Json<Value>> {
    let ident = resolve_user_auth(&state, &headers, Some("plugins:sync"))?;
    let deleted = state
        .hub_db
        .delete_cloud_plugin(&ident.user.id, &plugin_id)
        .map_err(ApiError::internal)?;
    Ok(Json(json!({ "deleted": deleted })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreateShareReq {
    kind: String,
    title: String,
    payload: Value,
    ttl_hours: Option<i64>,
}

async fn create_share(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateShareReq>,
) -> ApiResult<Json<Value>> {
    let ident = resolve_user_auth(&state, &headers, None)?;
    let share = state
        .hub_db
        .create_share(
            &req.kind,
            &req.title,
            &req.payload,
            &ident.user.username,
            req.ttl_hours,
        )
        .map_err(ApiError::internal)?;
    let url = format!("{}/s/{}", state.config.public_base_url, share.token);
    Ok(Json(json!({ "share": share, "url": url })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BotBindReq {
    group_id: String,
    qq_openid: String,
    game_name: String,
    tag_line: Option<String>,
    puuid: Option<String>,
    platform_id: Option<String>,
    #[serde(default = "default_true")]
    share_to_group: bool,
}

async fn bot_bind(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<BotBindReq>,
) -> ApiResult<Json<Value>> {
    let _bot = resolve_bot_auth(&state, &headers, Some(&req.group_id))?;

    let (puuid, platform_id, game_name, tag_line, profile_icon_id) =
        if let Some(explicit_puuid) = req.puuid.as_deref().filter(|s| !s.trim().is_empty()) {
            (
                explicit_puuid.trim().to_string(),
                req.platform_id.clone().unwrap_or_default(),
                req.game_name.trim().to_string(),
                req.tag_line.clone().unwrap_or_default(),
                0i64,
            )
        } else {
            let found = state
                .matches_db
                .find_player_by_riot_id(&req.game_name, req.tag_line.as_deref())
                .map_err(|e| ApiError::internal(e.to_string()))?
                .ok_or_else(|| {
                    ApiError::not_found(
                        "暂未在云端战绩库中检索到该 Riot ID。请先由任意同车队成员使用 Orianna 同步一局包含你的对局，或直接传入 PUUID 完成绑定。",
                    )
                })?;
            (
                found.puuid,
                req.platform_id.unwrap_or(found.platform_id),
                found.game_name,
                found.tag_line,
                found.profile_icon_id,
            )
        };

    let binding = state
        .hub_db
        .upsert_binding(
            None,
            Some(req.qq_openid.trim()),
            Some(req.group_id.trim()),
            &puuid,
            &platform_id,
            &game_name,
            &tag_line,
            profile_icon_id,
            req.share_to_group,
            "qq_claim",
        )
        .map_err(ApiError::bad_request)?;

    Ok(Json(json!({ "ok": true, "binding": binding })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BotPrivacyReq {
    group_id: String,
    qq_openid: String,
    #[serde(default)]
    share_to_group: bool,
    #[serde(default)]
    unbind: bool,
}

async fn bot_privacy(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<BotPrivacyReq>,
) -> ApiResult<Json<Value>> {
    let _bot = resolve_bot_auth(&state, &headers, Some(&req.group_id))?;
    let updated = state
        .hub_db
        .set_qq_group_privacy(&req.group_id, &req.qq_openid, req.share_to_group, req.unbind)
        .map_err(ApiError::internal)?;
    Ok(Json(json!({ "ok": updated })))
}

async fn bot_group_members(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(group_id): Path<String>,
) -> ApiResult<Json<Value>> {
    let _bot = resolve_bot_auth(&state, &headers, Some(&group_id))?;
    let bindings = state
        .hub_db
        .list_group_authorized_bindings(&group_id)
        .map_err(ApiError::internal)?;
    Ok(Json(json!({ "members": bindings })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BotRecentParams {
    qq_openid: Option<String>,
    puuid: Option<String>,
    queue_id: Option<i64>,
    #[serde(default = "default_bot_count")]
    count: u32,
    #[serde(default = "default_true")]
    create_share: bool,
}

fn default_bot_count() -> u32 {
    10
}

async fn bot_group_recent(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(group_id): Path<String>,
    Query(q): Query<BotRecentParams>,
) -> ApiResult<Json<Value>> {
    let _bot = resolve_bot_auth(&state, &headers, Some(&group_id))?;
    let authorized = state
        .hub_db
        .list_group_authorized_bindings(&group_id)
        .map_err(ApiError::internal)?;

    let binding = if let Some(qq) = &q.qq_openid {
        let raw_b = state
            .hub_db
            .find_group_binding_by_qq(&group_id, qq)
            .map_err(ApiError::internal)?;
        match raw_b {
            None => {
                return Ok(Json(json!({
                    "status": "unbound",
                    "detail": "该群成员尚未在本群绑定 Riot ID，可发送 /lol bind 游戏名#标签 完成绑定。",
                })));
            }
            Some(b) if !b.share_to_group => {
                return Ok(Json(json!({
                    "status": "not_shared",
                    "detail": "该群成员已关闭本群战绩共享权限，不能查看其战绩。",
                })));
            }
            Some(b) => b,
        }
    } else if let Some(puuid) = &q.puuid {
        match authorized.into_iter().find(|b| b.puuid == *puuid) {
            Some(b) => b,
            None => {
                return Ok(Json(json!({
                    "status": "not_shared",
                    "detail": "目标玩家未向本群授权共享战绩。",
                })));
            }
        }
    } else {
        return Err(ApiError::bad_request("需提供 qq_openid 或 puuid"));
    };

    let page = state
        .matches_db
        .query_matches(&MatchListFilter {
            puuid: binding.puuid.clone(),
            queue_id: q.queue_id,
            position: None,
            champion_id: None,
            page: 1,
            page_size: q.count.clamp(1, 30),
        })
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let games_cnt = page.items.len();
    let wins = page.items.iter().filter(|m| m.win).count();
    let avg_kda = if games_cnt > 0 {
        page.items
            .iter()
            .map(|m| m.stats.get("calc_kda").copied().unwrap_or(0.0))
            .sum::<f64>()
            / games_cnt as f64
    } else {
        0.0
    };
    let avg_dmg = if games_cnt > 0 {
        page.items
            .iter()
            .map(|m| {
                m.stats
                    .get("total_damage_dealt_to_champions")
                    .copied()
                    .unwrap_or(0.0)
            })
            .sum::<f64>()
            / games_cnt as f64
    } else {
        0.0
    };

    let tl_keys: Vec<(String, i64)> = page
        .items
        .iter()
        .map(|m| (m.platform_id.clone(), m.game_id))
        .collect();
    let tl_present = state
        .matches_db
        .has_timelines_batch(&tl_keys)
        .unwrap_or_default();
    let enriched_matches: Vec<Value> = page
        .items
        .iter()
        .map(|m| {
            let mut val = json!(m);
            if let Some(obj) = val.as_object_mut() {
                obj.insert(
                    "hasTimeline".to_string(),
                    json!(tl_present.contains(&(m.platform_id.clone(), m.game_id))),
                );
            }
            val
        })
        .collect();

    let mut share_url: Option<String> = None;
    if q.create_share && games_cnt > 0 {
        if let Some(latest) = page.items.first() {
            if let Ok(Some(detail)) = state
                .matches_db
                .get_match_detail(&latest.platform_id, latest.game_id)
            {
                let masked = mask_unauthorized_participants(detail, &state.hub_db, &group_id);
                let timeline_analysis = analyze_match_timeline_bundle(&masked, Some(&binding.puuid));
                let mut share_payload = json!(masked);
                if let (Some(obj), Some(analysis)) =
                    (share_payload.as_object_mut(), timeline_analysis)
                {
                    obj.insert("timelineAnalysis".to_string(), json!(analysis));
                }
                let title = format!("{} 最近对局详情", binding.game_name);
                if let Ok(share) = state.hub_db.create_share(
                    "match",
                    &title,
                    &share_payload,
                    "bot",
                    Some(72),
                ) {
                    share_url = Some(format!("{}/s/{}", state.config.public_base_url, share.token));
                }
            }
        }
    }

    Ok(Json(json!({
        "status": "available",
        "player": binding,
        "summary": {
            "sampleSize": games_cnt,
            "totalInDb": page.total,
            "wins": wins,
            "losses": games_cnt.saturating_sub(wins),
            "winRate": if games_cnt > 0 { wins as f64 / games_cnt as f64 } else { 0.0 },
            "avgKda": (avg_kda * 100.0).round() / 100.0,
            "avgDamage": avg_dmg.round(),
        },
        "matches": enriched_matches,
        "latestMatchShareUrl": share_url,
    })))
}

fn mask_unauthorized_participants(
    mut detail: orianna_core::MatchFullDetail,
    hub_db: &HubDb,
    group_id: &str,
) -> orianna_core::MatchFullDetail {
    let auth_bindings = hub_db
        .list_group_authorized_bindings(group_id)
        .unwrap_or_default();
    let auth_puuids: HashSet<String> = auth_bindings.into_iter().map(|b| b.puuid).collect();

    for p in &mut detail.participants {
        if !auth_puuids.contains(&p.puuid) {
            p.riot_id_game_name = if p.champion_name.is_empty() {
                format!("召唤师#{}", p.participant_id)
            } else {
                format!("路人({})", p.champion_name)
            };
            p.riot_id_tagline = String::new();
            p.summoner_name = String::new();
        }
    }
    detail
}

async fn bot_group_match_detail(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((group_id, platform_id, game_id)): Path<(String, String, i64)>,
) -> ApiResult<Json<Value>> {
    let _bot = resolve_bot_auth(&state, &headers, Some(&group_id))?;
    let detail = state
        .matches_db
        .get_match_detail(&platform_id, game_id)
        .map_err(|e| ApiError::internal(e.to_string()))?
        .ok_or_else(|| ApiError::not_found("未找到该对局记录"))?;

    let auth_bindings = state
        .hub_db
        .list_group_authorized_bindings(&group_id)
        .map_err(ApiError::internal)?;
    let auth_map: HashMap<&str, &crate::hub_db::PlayerBinding> = auth_bindings
        .iter()
        .map(|b| (b.puuid.as_str(), b))
        .collect();

    let matched_members: Vec<Value> = detail
        .participants
        .iter()
        .filter_map(|p| {
            auth_map.get(p.puuid.as_str()).map(|b| {
                json!({
                    "qqOpenid": b.qq_openid,
                    "puuid": b.puuid,
                    "gameName": b.game_name,
                    "teamId": p.team_id,
                    "championId": p.champion_id,
                    "championName": p.champion_name,
                    "win": p.win,
                    "kills": p.stats.get("kills").copied().unwrap_or(0.0),
                    "deaths": p.stats.get("deaths").copied().unwrap_or(0.0),
                    "assists": p.stats.get("assists").copied().unwrap_or(0.0),
                    "kda": p.stats.get("calc_kda").copied().unwrap_or(0.0),
                    "damage": p.stats.get("total_damage_dealt_to_champions").copied().unwrap_or(0.0),
                    "damageTaken": p.stats.get("total_damage_taken").copied().unwrap_or(0.0),
                    "gold": p.stats.get("gold_earned").copied().unwrap_or(0.0),
                    "vision": p.stats.get("vision_score").copied().unwrap_or(0.0),
                })
            })
        })
        .collect();

    if matched_members.is_empty() {
        return Err(ApiError::forbidden("该对局中不含本群已授权成员"));
    }

    let first_matched_puuid = matched_members
        .first()
        .and_then(|m| m.get("puuid"))
        .and_then(|v| v.as_str())
        .map(String::from);

    let masked = mask_unauthorized_participants(detail, &state.hub_db, &group_id);
    let timeline_analysis = analyze_match_timeline_bundle(&masked, first_matched_puuid.as_deref());
    let timeline_overview = timeline_analysis.as_ref().map(|b| b.overview.clone());
    let mut share_payload = json!(masked);
    if let (Some(obj), Some(analysis)) = (share_payload.as_object_mut(), timeline_analysis) {
        obj.insert("timelineAnalysis".to_string(), json!(analysis));
    }

    let share = state
        .hub_db
        .create_share(
            "match",
            &format!("对局复盘 #{}", game_id),
            &share_payload,
            "bot",
            Some(72),
        )
        .map_err(ApiError::internal)?;
    let share_url = format!("{}/s/{}", state.config.public_base_url, share.token);

    Ok(Json(json!({
        "detail": masked,
        "groupMembers": matched_members,
        "timelineOverview": timeline_overview,
        "shareUrl": share_url,
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BotTimelineSliceParams {
    #[serde(alias = "qq_openid")]
    qq_openid: Option<String>,
    #[serde(alias = "prefer_qq_openid")]
    prefer_qq_openid: Option<String>,
    puuid: Option<String>,
    position: Option<String>,
    objective: Option<String>,
    #[serde(alias = "fight_index")]
    fight_index: Option<usize>,
}

async fn bot_group_match_timeline_slice(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((group_id, platform_id, game_id, slice)): Path<(String, String, i64, String)>,
    Query(q): Query<BotTimelineSliceParams>,
) -> ApiResult<Json<Value>> {
    let _bot = resolve_bot_auth(&state, &headers, Some(&group_id))?;
    let detail = state
        .matches_db
        .get_match_detail(&platform_id, game_id)
        .map_err(|e| ApiError::internal(e.to_string()))?
        .ok_or_else(|| ApiError::not_found("未找到该对局记录"))?;

    let auth_bindings = state
        .hub_db
        .list_group_authorized_bindings(&group_id)
        .map_err(ApiError::internal)?;
    let auth_puuids: HashSet<&str> = auth_bindings.iter().map(|b| b.puuid.as_str()).collect();

    let first_member_puuid: Option<String> = detail
        .participants
        .iter()
        .find(|p| auth_puuids.contains(p.puuid.as_str()))
        .map(|p| p.puuid.clone());

    if first_member_puuid.is_none() {
        return Err(ApiError::forbidden("该对局中不含本群已授权成员"));
    }

    // Resolve optional target member with strict group privacy checks
    let mut target_puuid: Option<String> = None;
    if let Some(qq) = q.qq_openid.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        match state
            .hub_db
            .find_group_binding_by_qq(&group_id, qq)
            .map_err(ApiError::internal)?
        {
            None => {
                return Ok(Json(json!({
                    "status": "unbound",
                    "detail": "该群成员尚未在本群绑定 Riot ID。",
                })));
            }
            Some(b) if !b.share_to_group => {
                return Ok(Json(json!({
                    "status": "not_shared",
                    "detail": "该群成员未开启本群战绩共享权限，不能查看其个人时间线。",
                })));
            }
            Some(b) => target_puuid = Some(b.puuid),
        }
    } else if let Some(raw_puuid) = q.puuid.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if !auth_puuids.contains(raw_puuid) {
            return Ok(Json(json!({
                "status": "not_shared",
                "detail": "目标玩家未向本群授权共享战绩。",
            })));
        }
        target_puuid = Some(raw_puuid.to_string());
    } else if let Some(pref_qq) = q
        .prefer_qq_openid
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        // Soft preference (e.g. message sender querying an explicit game_id without target):
        // select sender only if bound, authorized for group sharing, AND present in this match;
        // otherwise silently fall back to `first_member_puuid`.
        if let Ok(Some(b)) = state.hub_db.find_group_binding_by_qq(&group_id, pref_qq) {
            if b.share_to_group && detail.participants.iter().any(|p| p.puuid == b.puuid) {
                target_puuid = Some(b.puuid);
            }
        }
    }

    if let Some(ref tp) = target_puuid {
        if !detail.participants.iter().any(|p| p.puuid == *tp) {
            return Ok(Json(json!({
                "status": "not_in_match",
                "detail": "目标玩家未参与该对局。",
            })));
        }
    }

    let norm_slice = slice.trim().to_lowercase();
    if !matches!(
        norm_slice.as_str(),
        "overview" | "laning" | "objectives" | "turning-points" | "turning_points" | "player"
    ) {
        return Err(ApiError::bad_request(format!(
            "不支持的时间线切片类型: {}（可选: overview, laning, objectives, turning-points, player）",
            norm_slice
        )));
    }

    if detail.timeline.is_none() {
        return Ok(Json(json!({
            "status": "no_timeline",
            "matchInfo": {
                "platformId": detail.match_info.platform_id,
                "gameId": detail.match_info.game_id,
                "queueId": detail.match_info.queue_id,
                "gameMode": detail.match_info.game_mode,
                "gameDuration": detail.match_info.game_duration,
            },
            "detail": "该对局暂未存储时间线数据。请在 Orianna 桌面端保持连接并同步，或在战绩详情页点击「拉取时间线」后自动推送至云端。",
        })));
    }

    // Mask unauthorized stranger identities BEFORE computing any timeline slice!
    let masked = mask_unauthorized_participants(detail, &state.hub_db, &group_id);
    let match_info_json = json!({
        "platformId": masked.match_info.platform_id,
        "gameId": masked.match_info.game_id,
        "queueId": masked.match_info.queue_id,
        "gameMode": masked.match_info.game_mode,
        "gameDuration": masked.match_info.game_duration,
        "gameCreation": masked.match_info.game_creation,
    });

    let payload_val: Value = match norm_slice.as_str() {
        "overview" => json!(analyze_timeline_overview(&masked)),
        "laning" => json!(analyze_laning_phase(
            &masked,
            target_puuid.as_deref(),
            q.position.as_deref(),
        )),
        "objectives" => json!(analyze_objective_fights(
            &masked,
            q.objective.as_deref(),
            q.fight_index,
        )),
        "turning-points" | "turning_points" => json!(analyze_turning_points(&masked)),
        "player" => {
            let resolved = target_puuid.or(first_member_puuid).unwrap_or_default();
            json!(analyze_player_pacing(&masked, &resolved))
        }
        _ => unreachable!(),
    };

    Ok(Json(json!({
        "status": "available",
        "slice": norm_slice,
        "matchInfo": match_info_json,
        "data": payload_val,
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BotSynergyParams {
    qq_openid: String,
    #[serde(default = "default_synergy_limit")]
    limit_games: u32,
    #[serde(default = "default_min_together")]
    min_together: u32,
}

async fn bot_group_synergy(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(group_id): Path<String>,
    Query(q): Query<BotSynergyParams>,
) -> ApiResult<Json<Value>> {
    let _bot = resolve_bot_auth(&state, &headers, Some(&group_id))?;
    let binding = match state
        .hub_db
        .find_group_binding_by_qq(&group_id, &q.qq_openid)
        .map_err(ApiError::internal)?
    {
        Some(b) if b.share_to_group => b,
        Some(_) => {
            return Ok(Json(json!({
                "status": "not_shared",
                "detail": "该群成员未开启本群共享权限。",
            })));
        }
        None => {
            return Ok(Json(json!({
                "status": "unbound",
                "detail": "该群成员尚未绑定 Riot ID。",
            })));
        }
    };

    let auth_bindings = state
        .hub_db
        .list_group_authorized_bindings(&group_id)
        .map_err(ApiError::internal)?;
    let auth_puuids: HashSet<String> = auth_bindings.iter().map(|b| b.puuid.clone()).collect();

    let all_rows = state
        .matches_db
        .get_squad_synergy(&binding.puuid, q.limit_games, q.min_together)
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let group_rows: Vec<_> = all_rows
        .into_iter()
        .filter(|r| auth_puuids.contains(&r.teammate_puuid))
        .collect();

    Ok(Json(json!({
        "status": "available",
        "player": binding,
        "teammates": group_rows,
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BotCompareReq {
    qq_openids: Vec<String>,
    queue_id: Option<i64>,
    #[serde(default = "default_compare_limit")]
    limit: u32,
}

fn default_compare_limit() -> u32 {
    20
}

async fn bot_group_compare(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(group_id): Path<String>,
    Json(req): Json<BotCompareReq>,
) -> ApiResult<Json<Value>> {
    let _bot = resolve_bot_auth(&state, &headers, Some(&group_id))?;
    let auth = state
        .hub_db
        .list_group_authorized_bindings(&group_id)
        .map_err(ApiError::internal)?;

    let mut targets = Vec::new();
    for qid in &req.qq_openids {
        if let Some(b) = auth
            .iter()
            .find(|b| b.qq_openid.as_deref() == Some(qid.as_str()))
        {
            targets.push(b.clone());
        }
    }
    if targets.is_empty() {
        return Ok(Json(json!({
            "status": "empty",
            "detail": "所选成员均未绑定或未开启本群战绩共享。",
        })));
    }

    let query: PluginDataQuery = serde_json::from_value(json!({
        "entity": "match_games",
        "filters": {
            "limit": req.limit.clamp(5, 100),
            "queueId": req.queue_id,
        },
        "metrics": [
            { "field": "win", "aggregate": "avg", "alias": "win_rate" },
            { "field": "calc_kda", "aggregate": "avg", "alias": "avg_kda" },
            { "field": "damage_per_minute", "aggregate": "avg", "alias": "avg_dpm" },
            { "field": "gold_per_minute", "aggregate": "avg", "alias": "avg_gpm" },
            { "field": "vision_score_per_minute", "aggregate": "avg", "alias": "avg_vspm" },
            { "field": "kill_participation_rate", "aggregate": "avg", "alias": "avg_kp" },
            { "field": "game_id", "aggregate": "count", "alias": "games" }
        ]
    }))
    .map_err(|e| ApiError::internal(e.to_string()))?;

    let players: Vec<PlayerQueryInput> = targets
        .iter()
        .map(|b| PlayerQueryInput {
            puuid: b.puuid.clone(),
            game_name: b.game_name.clone(),
        })
        .collect();

    let datasets = state
        .matches_db
        .run_plugin_query(&query, &players, None)
        .map_err(|e| ApiError::internal(e.to_string()))?;

    let share = state
        .hub_db
        .create_share(
            "compare",
            "群友多维对比",
            &json!({ "datasets": datasets, "queueId": req.queue_id, "limit": req.limit }),
            "bot",
            Some(72),
        )
        .map_err(ApiError::internal)?;

    Ok(Json(json!({
        "status": "available",
        "datasets": datasets,
        "shareUrl": format!("{}/s/{}", state.config.public_base_url, share.token),
    })))
}

const MAX_BOT_GROUP_PLAYERS: usize = 12;

#[derive(Deserialize)]
struct BotSchemaParams {
    q: Option<String>,
    entity: Option<String>,
    #[serde(default)]
    all: Option<bool>,
}

async fn bot_schema(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<BotSchemaParams>,
) -> ApiResult<Json<Value>> {
    let _bot = resolve_bot_auth(&state, &headers, None)?;
    let schema = describe_schema(
        q.q.as_deref(),
        q.entity.as_deref(),
        q.all.unwrap_or(false),
    );
    Ok(Json(schema))
}

/// Strictly resolve authorized group members (`share_to_group == true`, capped at 12, deduplicated
/// by PUUID) for multi-player bot custom charting and dataset queries.
fn resolve_authorized_group_targets(
    hub_db: &HubDb,
    group_id: &str,
    single_qq: Option<&str>,
    qq_openids: &[String],
    all_members: bool,
) -> ApiResult<(Vec<crate::hub_db::PlayerBinding>, usize)> {
    let auth = hub_db
        .list_group_authorized_bindings(group_id)
        .map_err(ApiError::internal)?;

    let mut selected: Vec<crate::hub_db::PlayerBinding> = Vec::new();
    let mut seen_puuids: HashSet<String> = HashSet::new();
    let mut skipped_count = 0usize;

    if all_members {
        for b in auth {
            if !seen_puuids.insert(b.puuid.clone()) {
                continue;
            }
            if selected.len() < MAX_BOT_GROUP_PLAYERS {
                selected.push(b);
            } else {
                skipped_count += 1;
            }
        }
        return Ok((selected, skipped_count));
    }

    let mut requested: Vec<String> = Vec::new();
    let mut seen_req: HashSet<String> = HashSet::new();
    if let Some(one) = single_qq.map(str::trim).filter(|s| !s.is_empty()) {
        if seen_req.insert(one.to_string()) {
            requested.push(one.to_string());
        }
    }
    for raw in qq_openids {
        let trimmed = raw.trim();
        if !trimmed.is_empty() && seen_req.insert(trimmed.to_string()) {
            requested.push(trimmed.to_string());
        }
    }

    for qid in requested {
        match auth
            .iter()
            .find(|b| b.qq_openid.as_deref() == Some(qid.as_str()))
        {
            Some(b) => {
                if !seen_puuids.insert(b.puuid.clone()) {
                    continue;
                }
                if selected.len() < MAX_BOT_GROUP_PLAYERS {
                    selected.push(b.clone());
                } else {
                    skipped_count += 1;
                }
            }
            None => {
                // Unbound or `share_to_group == false`: never expose or leak reason.
                skipped_count += 1;
            }
        }
    }

    Ok((selected, skipped_count))
}

fn bindings_to_resolved_json(bindings: &[crate::hub_db::PlayerBinding]) -> Vec<Value> {
    bindings
        .iter()
        .map(|b| {
            json!({
                "qqOpenid": b.qq_openid,
                "puuid": b.puuid,
                "gameName": b.game_name,
                "tagLine": b.tag_line,
                "platformId": b.platform_id,
            })
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BotCraftPluginReq {
    #[serde(default)]
    qq_openid: Option<String>,
    #[serde(default)]
    qq_openids: Vec<String>,
    #[serde(default)]
    all_members: bool,
    config: PluginConfig,
    #[serde(default)]
    global_filters: Option<GlobalFilters>,
}

async fn bot_craft_plugin(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(group_id): Path<String>,
    Json(req): Json<BotCraftPluginReq>,
) -> ApiResult<Json<Value>> {
    let _bot = resolve_bot_auth(&state, &headers, Some(&group_id))?;
    let (resolved, skipped_count) = resolve_authorized_group_targets(
        &state.hub_db,
        &group_id,
        req.qq_openid.as_deref(),
        &req.qq_openids,
        req.all_members,
    )?;
    let resolved_json = bindings_to_resolved_json(&resolved);

    let report = validate_plugin_config(&req.config);
    if !report.valid {
        return Ok(Json(json!({
            "valid": false,
            "errors": report.errors,
            "resolvedPlayers": resolved_json,
            "skippedCount": skipped_count,
        })));
    }

    let mut preview_datasets = Vec::new();
    if !resolved.is_empty() {
        let players: Vec<PlayerQueryInput> = resolved
            .iter()
            .map(|b| PlayerQueryInput {
                puuid: b.puuid.clone(),
                game_name: b.game_name.clone(),
            })
            .collect();
        match state.matches_db.run_plugin_query(
            &req.config.data_query,
            &players,
            req.global_filters.as_ref(),
        ) {
            Ok(ds) => preview_datasets = ds,
            Err(e) => {
                return Ok(Json(json!({
                    "valid": false,
                    "errors": [format!("SQL 干跑执行失败: {}", e)],
                    "resolvedPlayers": resolved_json,
                    "skippedCount": skipped_count,
                })));
            }
        }
    }

    let title = req
        .config
        .manifest
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("AI 生成插件")
        .to_string();

    let share = state
        .hub_db
        .create_share(
            "plugin",
            &title,
            &json!({
                "plugin": req.config,
                "datasets": preview_datasets,
                "globalFilters": req.global_filters,
            }),
            "bot_ai",
            Some(72),
        )
        .map_err(ApiError::internal)?;

    Ok(Json(json!({
        "valid": true,
        "errors": [],
        "resolvedPlayers": resolved_json,
        "skippedCount": skipped_count,
        "previewDatasets": preview_datasets,
        "shareUrl": format!("{}/s/{}", state.config.public_base_url, share.token),
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BotGroupQueryReq {
    #[serde(default)]
    qq_openids: Vec<String>,
    #[serde(default)]
    all_members: bool,
    query: PluginDataQuery,
    #[serde(default)]
    global_filters: Option<GlobalFilters>,
    #[serde(default)]
    max_rows_per_player: Option<usize>,
}

async fn bot_group_query(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(group_id): Path<String>,
    Json(req): Json<BotGroupQueryReq>,
) -> ApiResult<Json<Value>> {
    let _bot = resolve_bot_auth(&state, &headers, Some(&group_id))?;
    let (resolved, skipped_count) = resolve_authorized_group_targets(
        &state.hub_db,
        &group_id,
        None,
        &req.qq_openids,
        req.all_members,
    )?;
    let resolved_json = bindings_to_resolved_json(&resolved);

    if resolved.is_empty() {
        return Ok(Json(json!({
            "status": "empty",
            "detail": "所选成员均未在本群绑定或未开启战绩共享。",
            "resolvedPlayers": [],
            "skippedCount": skipped_count,
            "datasets": [],
        })));
    }

    let players: Vec<PlayerQueryInput> = resolved
        .iter()
        .map(|b| PlayerQueryInput {
            puuid: b.puuid.clone(),
            game_name: b.game_name.clone(),
        })
        .collect();

    let mut datasets = state
        .matches_db
        .run_plugin_query(&req.query, &players, req.global_filters.as_ref())
        .map_err(|e| match e {
            CoreError::PluginValidation(_)
            | CoreError::ExpressionParse(_)
            | CoreError::InvalidInput(_) => ApiError::bad_request(e.to_string()),
            other => ApiError::internal(other.to_string()),
        })?;

    let row_cap = req.max_rows_per_player.unwrap_or(100).clamp(1, 200);
    for ds in &mut datasets {
        if ds.rows.len() > row_cap {
            ds.rows.truncate(row_cap);
        }
    }

    Ok(Json(json!({
        "status": "available",
        "resolvedPlayers": resolved_json,
        "skippedCount": skipped_count,
        "datasets": datasets,
    })))
}

async fn bot_group_live(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(group_id): Path<String>,
) -> ApiResult<Json<Value>> {
    let _bot = resolve_bot_auth(&state, &headers, Some(&group_id))?;
    let auth = state
        .hub_db
        .list_group_authorized_bindings(&group_id)
        .map_err(ApiError::internal)?;
    let puuids: Vec<String> = auth.iter().map(|b| b.puuid.clone()).collect();
    let live = state
        .hub_db
        .list_active_live_presence(&puuids)
        .map_err(ApiError::internal)?;
    Ok(Json(json!({ "active": live })))
}

#[derive(Deserialize)]
struct WeeklyParams {
    #[serde(default = "default_days")]
    days: i64,
}
fn default_days() -> i64 {
    7
}

async fn bot_group_weekly(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(group_id): Path<String>,
    Query(q): Query<WeeklyParams>,
) -> ApiResult<Json<Value>> {
    let _bot = resolve_bot_auth(&state, &headers, Some(&group_id))?;
    let auth = state
        .hub_db
        .list_group_authorized_bindings(&group_id)
        .map_err(ApiError::internal)?;
    let puuids: Vec<String> = auth.iter().map(|b| b.puuid.clone()).collect();
    let since_ms = (now_unix() - q.days.clamp(1, 30) * 86400) * 1000;
    let rows = state
        .matches_db
        .get_group_weekly_stats(&puuids, since_ms)
        .map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(Json(json!({
        "days": q.days.clamp(1, 30),
        "players": rows,
    })))
}

async fn bot_pending_events(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let bot = resolve_bot_auth(&state, &headers, None)?;
    let events: Vec<_> = state
        .hub_db
        .list_ready_squad_events()
        .map_err(ApiError::internal)?
        .into_iter()
        .filter(|ev| bot.can_access_group(&ev.group_id))
        .collect();
    Ok(Json(json!({ "events": events })))
}

async fn bot_ack_event(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Json<Value>> {
    let _bot = resolve_bot_auth(&state, &headers, None)?;
    let acked = state
        .hub_db
        .ack_squad_event(id)
        .map_err(ApiError::internal)?;
    Ok(Json(json!({ "acked": acked })))
}
