//! Autenticación y autorización de la API.
//!
//! Quién hace cada petición (en este orden):
//! 1. `Authorization: Bearer oqa_…`: token de API con nombre de un usuario (scripts, CI, MCP por HTTP).
//! 2. `Authorization: Bearer <ORQESTRAI_API_TOKEN>` o cookie `orqestrai_token`: token de instalación
//!    (compatibilidad). Actúa como el dueño (`ORQESTRAI_OWNER_ID`) con rol admin.
//! 3. Cookie HttpOnly `orqestrai_session`: sesión de la UI de un usuario.
//! 4. Nada: solo se permite mientras no exista ningún usuario ni token de instalación (instalación
//!    local recién hecha). En cuanto hay usuarios, toda la API exige identificarse.
//!
//! Después se aplica el rol mínimo de la ruta (`permissions`), la protección CSRF de las sesiones y
//! el cambio de contraseña obligatorio. La identidad queda disponible para los handlers con
//! [`current`] / [`actor_id`] durante la petición.

use crate::api::handlers::AppState;
use crate::api::permissions;
use crate::users::{self, Role, User};
use axum::{
    body::Body,
    extract::{ConnectInfo, Path, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const LEGACY_COOKIE: &str = "orqestrai_token";
const SESSION_COOKIE: &str = "orqestrai_session";
const LEGACY_COOKIE_MAX_AGE_SECS: u64 = 60 * 60 * 24 * 30;

static API_TOKEN: OnceLock<Option<String>> = OnceLock::new();

/// Token de instalación configurado (`ORQESTRAI_API_TOKEN`), si lo hay.
pub fn api_token() -> Option<&'static str> {
    API_TOKEN
        .get_or_init(|| {
            std::env::var("ORQESTRAI_API_TOKEN")
                .ok()
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
        })
        .as_deref()
}

fn token_is_well_formed(t: &str) -> bool {
    t.len() >= 16 && t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn is_loopback(host: &str) -> bool {
    let h = host.trim().trim_start_matches('[').trim_end_matches(']');
    h == "localhost" || h.parse::<std::net::IpAddr>().map(|ip| ip.is_loopback()).unwrap_or(false)
}

/// Valida la combinación host + credenciales antes de abrir el puerto. Fuera de localhost hace falta
/// un token de instalación o al menos un usuario (sin ellos, cualquiera en la red controlaría el hub).
pub fn check_bind_security(host: &str, has_users: bool) -> Result<(), String> {
    match api_token() {
        Some(t) if !token_is_well_formed(t) => Err(
            "ORQESTRAI_API_TOKEN debe tener al menos 16 caracteres [A-Za-z0-9-_.] (genera uno con: openssl rand -hex 32)".into(),
        ),
        Some(_) => Ok(()),
        None if has_users || is_loopback(host) => Ok(()),
        None if std::env::var("ORQESTRAI_ALLOW_UNAUTHENTICATED").as_deref() == Ok("1") => {
            tracing::warn!(
                "⚠️ La API escucha en {} SIN autenticación (ORQESTRAI_ALLOW_UNAUTHENTICATED=1). Cualquiera en tu red puede controlar el hub.",
                host
            );
            Ok(())
        }
        None => Err(format!(
            "El hub va a escuchar en {} (fuera de localhost) sin usuarios ni ORQESTRAI_API_TOKEN. Crea el primer usuario con `orqestrai user create --role admin`, define un token (openssl rand -hex 32) o usa --host 127.0.0.1.",
            host
        )),
    }
}

/// Comparación en tiempo constante respecto al contenido.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn bearer(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|t| t.trim().to_string())
}

fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.to_string())
}

fn is_install_token(t: &str) -> bool {
    api_token().is_some_and(|expected| constant_time_eq(t.as_bytes(), expected.as_bytes()))
}

// ───────────────────────── identidad de la petición ─────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Via {
    Session,
    ApiToken,
    InstallToken,
    Open,
}

#[derive(Debug, Clone)]
pub struct Identity {
    pub user_id: String,
    pub name: String,
    pub role: Role,
    pub via: Via,
    /// Token en claro de la sesión (solo `Via::Session`), para conservarla al cambiar la contraseña.
    pub session_token: Option<String>,
    pub must_change_password: bool,
}

impl Identity {
    pub fn from_user(u: &User, via: Via, session_token: Option<String>) -> Self {
        Identity {
            user_id: u.id.clone(),
            name: u.display_name.clone(),
            role: u.role(),
            via,
            session_token,
            must_change_password: u.must_change_password,
        }
    }
    pub fn owner(via: Via) -> Self {
        Identity {
            user_id: crate::owner::id().to_string(),
            name: crate::owner::name().to_string(),
            role: Role::Admin,
            via,
            session_token: None,
            must_change_password: false,
        }
    }
    /// Es una persona concreta que inició sesión (no un token de máquina ni el modo abierto).
    pub fn is_person(&self) -> bool {
        self.via == Via::Session
    }
}

tokio::task_local! {
    static CURRENT: Identity;
}

/// Identidad de la petición en curso (None fuera de una petición HTTP: runner, MCP stdio, tests).
pub fn current() -> Option<Identity> {
    CURRENT.try_with(|i| i.clone()).ok()
}

/// Id de quien hace la acción; fuera de una petición, el dueño de la instalación.
pub fn actor_id() -> String {
    current().map(|i| i.user_id).unwrap_or_else(|| crate::owner::id().to_string())
}

/// Nombre visible de quien hace la acción.
pub fn actor_name() -> String {
    current().map(|i| i.name).unwrap_or_else(|| crate::owner::name().to_string())
}

/// Rol de quien hace la acción; fuera de una petición (runner, MCP stdio), admin.
pub fn actor_role() -> Role {
    current().map(|i| i.role).unwrap_or(Role::Admin)
}

/// Atribución de una acción cuyo autor viene en el cuerpo de la petición: una persona con sesión
/// siempre firma con su propia identidad (no puede firmar por otro); un token de máquina puede
/// indicar el autor (p. ej. un agente que publica por HTTP).
pub fn attribute(claimed: Option<&str>) -> String {
    match current() {
        Some(i) if i.is_person() => i.user_id,
        _ => claimed.map(str::to_string).filter(|c| !c.trim().is_empty()).unwrap_or_else(actor_id),
    }
}

/// Ejecuta `f` como si lo hiciera `identity` (tests de handlers).
pub async fn with_identity<F: std::future::Future>(identity: Identity, f: F) -> F::Output {
    CURRENT.scope(identity, f).await
}

// ───────────────────────── ¿hay usuarios? ─────────────────────────

/// Una vez existe un usuario ya no se vuelve a cero (no se borra el último admin): se cachea el sí.
static HAS_USERS: AtomicBool = AtomicBool::new(false);

pub async fn has_users(pool: &sqlx::SqlitePool) -> bool {
    if HAS_USERS.load(Ordering::Relaxed) {
        return true;
    }
    let yes = users::count_users(pool).await > 0;
    if yes && !cfg!(test) {
        HAS_USERS.store(true, Ordering::Relaxed);
    }
    yes
}

// ───────────────────────── código de primer arranque ─────────────────────────

static SETUP_CODE: OnceLock<String> = OnceLock::new();

/// Código de un solo uso para crear el primer admin desde otra máquina. Se imprime en el log al
/// arrancar sin usuarios; desde la propia máquina (loopback) no hace falta.
pub fn setup_code() -> &'static str {
    SETUP_CODE.get_or_init(|| users::random_token(4).to_uppercase())
}

fn peer_is_loopback(ext: &axum::http::Extensions) -> bool {
    ext.get::<ConnectInfo<SocketAddr>>()
        .map(|ci| ci.0.ip().is_loopback())
        // Sin ConnectInfo (tests con el router directo) se trata como remoto: lo más restrictivo.
        .unwrap_or(false)
}

// ───────────────────────── límite de intentos ─────────────────────────

#[derive(Default)]
struct Attempts {
    fails: u32,
    locked_until: Option<Instant>,
}

static ATTEMPTS: OnceLock<Mutex<HashMap<String, Attempts>>> = OnceLock::new();
const FREE_ATTEMPTS: u32 = 5;
const MAX_LOCK_SECS: u64 = 15 * 60;

fn attempts() -> &'static Mutex<HashMap<String, Attempts>> {
    ATTEMPTS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Segundos que quedan de bloqueo para alguna de las claves, si los hay.
fn locked_for(keys: &[String]) -> Option<u64> {
    let map = attempts().lock().ok()?;
    let now = Instant::now();
    keys.iter()
        .filter_map(|k| map.get(k)?.locked_until)
        .filter(|t| *t > now)
        .map(|t| (t - now).as_secs().max(1))
        .max()
}

fn register_failure(keys: &[String]) {
    if let Ok(mut map) = attempts().lock() {
        for k in keys {
            let a = map.entry(k.clone()).or_default();
            a.fails += 1;
            if a.fails >= FREE_ATTEMPTS {
                let secs = (1u64 << (a.fails - FREE_ATTEMPTS).min(10)).min(MAX_LOCK_SECS);
                a.locked_until = Some(Instant::now() + Duration::from_secs(secs));
            }
        }
    }
}

fn register_success(keys: &[String]) {
    if let Ok(mut map) = attempts().lock() {
        for k in keys {
            map.remove(k);
        }
    }
}

// ───────────────────────── middleware ─────────────────────────

fn api_path(path: &str) -> &str {
    path.strip_prefix("/api").unwrap_or(path)
}

fn webhook_secret_configured() -> bool {
    ["GITHUB_WEBHOOK_SECRET", "ORQESTRAI_WEBHOOK_SECRET"]
        .iter()
        .any(|k| std::env::var(k).map(|v| !v.trim().is_empty()).unwrap_or(false))
}

/// Rutas que no exigen identificarse (cada una aplica su propia comprobación).
fn is_exempt(path: &str) -> bool {
    match api_path(path) {
        // logout siempre responde bien (y borra las cookies) aunque la sesión ya no exista
        "/auth/status" | "/auth/session" | "/auth/login" | "/auth/setup" | "/auth/logout" | "/auth/recover" => true,
        // El webhook valida su propia firma HMAC; sin secreto configurado no hay firma que
        // comprobar, así que en ese caso también exige credenciales.
        "/webhooks/github" => webhook_secret_configured(),
        _ => false,
    }
}

fn error(status: StatusCode, code: &str, message: &str) -> Response {
    (status, Json(serde_json::json!({ "error": code, "message": message }))).into_response()
}

/// Resuelve quién hace la petición. `None`: no se identificó.
async fn resolve_identity(state: &AppState, headers: &HeaderMap) -> Option<Identity> {
    if let Some(t) = bearer(headers) {
        if t.starts_with(users::API_TOKEN_PREFIX) {
            return users::resolve_api_token(&state.db, &t).await.map(|u| Identity::from_user(&u, Via::ApiToken, None));
        }
        return is_install_token(&t).then(|| Identity::owner(Via::InstallToken));
    }
    if let Some(s) = cookie(headers, SESSION_COOKIE) {
        if let Some(u) = users::resolve_session(&state.db, &s).await {
            return Some(Identity::from_user(&u, Via::Session, Some(s)));
        }
    }
    if let Some(t) = cookie(headers, LEGACY_COOKIE) {
        if is_install_token(&t) {
            return Some(Identity::owner(Via::InstallToken));
        }
    }
    if api_token().is_none() && !has_users(&state.db).await {
        return Some(Identity::owner(Via::Open));
    }
    None
}

/// Protección CSRF para sesiones de navegador: además de SameSite=Strict, una mutación con origen
/// distinto al del hub se rechaza.
fn cross_site(headers: &HeaderMap) -> bool {
    if let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        let host = headers.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("");
        let origin_host = origin.split("://").nth(1).unwrap_or(origin);
        let allowed = std::env::var("ORQESTRAI_CORS_ORIGINS")
            .unwrap_or_default()
            .split(',')
            .any(|o| !o.trim().is_empty() && o.trim() == origin);
        return origin_host != host && !allowed;
    }
    headers.get("sec-fetch-site").and_then(|v| v.to_str().ok()) == Some("cross-site")
}

pub async fn auth_middleware(State(state): State<Arc<AppState>>, req: Request<Body>, next: Next) -> Response {
    let path = req.uri().path().to_string();
    if is_exempt(&path) {
        return next.run(req).await;
    }
    let Some(identity) = resolve_identity(&state, req.headers()).await else {
        return error(StatusCode::UNAUTHORIZED, "unauthorized", "Inicia sesión o usa un token de API (Authorization: Bearer <token>)");
    };

    let method = req.method().clone();
    let mutating = !matches!(method, Method::GET | Method::HEAD | Method::OPTIONS);
    if identity.via == Via::Session && mutating && cross_site(req.headers()) {
        return error(StatusCode::FORBIDDEN, "cross_site", "Petición de otro origen rechazada");
    }
    let p = api_path(&path);
    if identity.must_change_password && !matches!(p, "/auth/password" | "/auth/logout" | "/me") {
        return error(StatusCode::FORBIDDEN, "password_change_required", "Debes cambiar tu contraseña antes de continuar");
    }
    let required = permissions::required_role(&method, &path);
    if identity.role < required {
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "error": "forbidden",
                "message": format!("Tu rol ({}) no permite esta acción; hace falta {}.", identity.role.label(), required.label()),
                "required_role": required.as_str(),
                "role": identity.role.as_str(),
            })),
        )
            .into_response();
    }
    CURRENT.scope(identity, next.run(req)).await
}

// ───────────────────────── cookies ─────────────────────────

fn secure_flag(headers: &HeaderMap) -> &'static str {
    let https = headers.get("x-forwarded-proto").and_then(|v| v.to_str().ok()) == Some("https")
        || std::env::var("ORQESTRAI_COOKIE_SECURE").as_deref() == Ok("1");
    if https { "; Secure" } else { "" }
}

fn set_cookie(res: &mut Response, value: String) {
    if let Ok(v) = HeaderValue::from_str(&value) {
        res.headers_mut().append(header::SET_COOKIE, v);
    }
}

fn session_cookie(token: &str, headers: &HeaderMap) -> String {
    format!(
        "{}={}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}{}",
        SESSION_COOKIE,
        token,
        users::SESSION_ABSOLUTE_SECS,
        secure_flag(headers)
    )
}

fn clear_cookies(res: &mut Response) {
    for name in [SESSION_COOKIE, LEGACY_COOKIE] {
        set_cookie(res, format!("{}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0", name));
    }
}

fn user_json(u: &User) -> serde_json::Value {
    serde_json::json!({
        "id": u.id,
        "username": u.username,
        "name": u.display_name,
        "email": u.email,
        "role": u.role,
        "must_change_password": u.must_change_password,
    })
}

async fn start_session(state: &AppState, user: &User, headers: &HeaderMap) -> Response {
    let ua = headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok());
    match users::create_session(&state.db, &user.id, ua).await {
        Ok(token) => {
            let mut res = (StatusCode::OK, Json(serde_json::json!({ "ok": true, "user": user_json(user) }))).into_response();
            set_cookie(&mut res, session_cookie(&token, headers));
            res
        }
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, "session_error", &e),
    }
}

async fn read_json<T: serde::de::DeserializeOwned>(req: Request<Body>) -> Result<T, Response> {
    let body = axum::body::to_bytes(req.into_body(), 64 * 1024)
        .await
        .map_err(|_| error(StatusCode::BAD_REQUEST, "bad_request", "Cuerpo inválido"))?;
    serde_json::from_slice::<T>(&body).map_err(|_| error(StatusCode::BAD_REQUEST, "bad_request", "Faltan datos o el formato no es válido"))
}

// ───────────────────────── handlers ─────────────────────────

/// Estado para la UI: si hay que crear el primer admin, iniciar sesión o ya hay sesión.
pub async fn auth_status(State(state): State<Arc<AppState>>, req: Request<Body>) -> Json<serde_json::Value> {
    let users_exist = has_users(&state.db).await;
    let identity = resolve_identity(&state, req.headers()).await;
    let setup_required = !users_exist;
    let loopback = peer_is_loopback(req.extensions());
    Json(serde_json::json!({
        // compatibilidad con la UI anterior
        "required": identity.is_none(),
        "authenticated": identity.is_some(),
        "users_exist": users_exist,
        "setup_required": setup_required,
        // mismo criterio que `setup`: basta el loopback solo si no hay token de instalación
        "setup_needs_code": setup_required
            && !identity.as_ref().is_some_and(|i| i.via == Via::InstallToken)
            && !(loopback && api_token().is_none()),
        "install_token_enabled": api_token().is_some(),
        "via": identity.as_ref().map(|i| i.via),
        "user": identity.as_ref().map(|i| serde_json::json!({
            "id": i.user_id, "name": i.name, "role": i.role.as_str(), "must_change_password": i.must_change_password,
        })),
    }))
}

#[derive(Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

pub async fn login(State(state): State<Arc<AppState>>, req: Request<Body>) -> Response {
    let headers = req.headers().clone();
    let peer = req.extensions().get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip().to_string()).unwrap_or_default();
    let lr: LoginRequest = match read_json(req).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let keys = vec![format!("u:{}", lr.username.trim().to_lowercase()), format!("ip:{}", peer)];
    if let Some(secs) = locked_for(&keys) {
        let mut res = error(
            StatusCode::TOO_MANY_REQUESTS,
            "too_many_attempts",
            &format!("Demasiados intentos fallidos. Vuelve a intentarlo en {} s.", secs),
        );
        if let Ok(v) = HeaderValue::from_str(&secs.to_string()) {
            res.headers_mut().insert(header::RETRY_AFTER, v);
        }
        return res;
    }
    match users::authenticate(&state.db, &lr.username, &lr.password).await {
        Some(mut user) => {
            register_success(&keys[..1]);
            // Contraseñas creadas antes de la política actual: se pide cambiarlas al entrar
            if !user.must_change_password && users::validate_password(&lr.password).is_err() {
                let _ = sqlx::query("UPDATE users SET must_change_password = 1 WHERE id = ?").bind(&user.id).execute(&state.db).await;
                user.must_change_password = true;
            }
            start_session(&state, &user, &headers).await
        }
        None => {
            register_failure(&keys);
            error(StatusCode::UNAUTHORIZED, "invalid_credentials", "Usuario o contraseña incorrectos")
        }
    }
}

pub async fn logout(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Some(s) = cookie(&headers, SESSION_COOKIE) {
        users::delete_session(&state.db, &s).await;
    }
    let mut res = (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response();
    clear_cookies(&mut res);
    res
}

#[derive(Deserialize)]
pub struct InstallTokenLogin {
    pub token: String,
}

/// Acceso con el token de instalación (compatibilidad con instalaciones anteriores).
pub async fn install_token_login(Json(req): Json<InstallTokenLogin>) -> Response {
    let Some(expected) = api_token() else {
        return error(StatusCode::NOT_FOUND, "no_install_token", "Esta instalación no usa token de instalación");
    };
    if !constant_time_eq(req.token.trim().as_bytes(), expected.as_bytes()) {
        return error(StatusCode::UNAUTHORIZED, "invalid_token", "Token incorrecto");
    }
    let mut res = (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response();
    set_cookie(
        &mut res,
        format!("{}={}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}", LEGACY_COOKIE, expected, LEGACY_COOKIE_MAX_AGE_SECS),
    );
    res
}

#[derive(Deserialize)]
pub struct SetupRequest {
    pub username: String,
    pub display_name: String,
    pub email: Option<String>,
    pub password: String,
    pub setup_code: Option<String>,
}

/// Primer arranque: crea el primer administrador. La cuenta se vincula al agente humano del dueño
/// (`ORQESTRAI_OWNER_ID`) si existe, para conservar su historial.
pub async fn setup(State(state): State<Arc<AppState>>, req: Request<Body>) -> Response {
    let headers = req.headers().clone();
    let loopback = peer_is_loopback(req.extensions());
    let sr: SetupRequest = match read_json(req).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    // Serializa el primer arranque: dos peticiones simultáneas no pueden crear dos "primeros" admins.
    static SETUP_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _guard = SETUP_LOCK.lock().await;
    if has_users(&state.db).await {
        return error(StatusCode::CONFLICT, "already_set_up", "La instalación ya tiene usuarios; inicia sesión");
    }
    let with_install_token = bearer(&headers).or_else(|| cookie(&headers, LEGACY_COOKIE)).is_some_and(|t| is_install_token(&t));
    // En el campo del código se acepta el código de primer arranque o el token de instalación
    let code_ok = sr.setup_code.as_deref().is_some_and(|c| {
        constant_time_eq(c.trim().to_uppercase().as_bytes(), setup_code().as_bytes()) || is_install_token(c.trim())
    });
    // Con token de instalación configurado, estar en loopback no basta: hay que demostrar que se tiene.
    let allowed = with_install_token || code_ok || (loopback && api_token().is_none());
    if !allowed {
        return error(
            StatusCode::FORBIDDEN,
            "setup_code_required",
            "Para crear el primer administrador hace falta el código de primer arranque que aparece en el log del hub (o acceder con el token de instalación)",
        );
    }
    let owner = crate::owner::id();
    let owner_is_human: bool = sqlx::query_scalar("SELECT COUNT(*) > 0 FROM agents WHERE id = ? AND provider = 'human'")
        .bind(owner)
        .fetch_one(&state.db)
        .await
        .unwrap_or(false);
    let created = users::create_user(
        &state.db,
        users::NewUser {
            username: &sr.username,
            display_name: &sr.display_name,
            email: sr.email.as_deref(),
            password: &sr.password,
            role: Role::Admin,
            link_agent_id: owner_is_human.then_some(owner),
            must_change_password: false,
        },
    )
    .await;
    match created {
        Ok(user) => {
            if !cfg!(test) {
                HAS_USERS.store(true, Ordering::Relaxed);
            }
            tracing::info!("👤 Primer administrador creado: {} ({})", user.username, user.id);
            start_session(&state, &user, &headers).await
        }
        Err(e) => error(StatusCode::UNPROCESSABLE_ENTITY, "invalid", &e),
    }
}

#[derive(Deserialize)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

pub async fn change_password(State(state): State<Arc<AppState>>, Json(req): Json<ChangePasswordRequest>) -> Response {
    let Some(me) = current().filter(|i| i.is_person()) else {
        return error(StatusCode::BAD_REQUEST, "no_session", "Solo con sesión de usuario");
    };
    let Some(user) = users::get_user(&state.db, &me.user_id).await else {
        return error(StatusCode::NOT_FOUND, "not_found", "Usuario no encontrado");
    };
    if users::authenticate(&state.db, &user.username, &req.current_password).await.is_none() {
        return error(StatusCode::UNAUTHORIZED, "invalid_credentials", "La contraseña actual no es correcta");
    }
    if req.current_password == req.new_password {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "same_password", "La nueva contraseña debe ser distinta");
    }
    match users::set_password(&state.db, &me.user_id, &req.new_password, false, me.session_token.as_deref()).await {
        Ok(()) => Json(serde_json::json!({ "ok": true })).into_response(),
        Err(e) => error(StatusCode::UNPROCESSABLE_ENTITY, "invalid", &e),
    }
}

/// Usuario actual. Fuera de una petición autenticada, el dueño de la instalación.
pub async fn me() -> Json<serde_json::Value> {
    let i = current().unwrap_or_else(|| Identity::owner(Via::Open));
    Json(serde_json::json!({
        "id": i.user_id,
        "name": i.name,
        "role": i.role.as_str(),
        "via": i.via,
        "must_change_password": i.must_change_password,
        "provider": "human",
        "model_name": "human",
        "status": "active",
    }))
}

// ── recuperación de contraseña con códigos

#[derive(Deserialize)]
pub struct RecoverRequest {
    pub username: String,
    pub code: String,
    pub new_password: String,
}

/// Restablece la contraseña con un código de recuperación (sin sesión). Mismo límite de intentos que el login.
pub async fn recover(State(state): State<Arc<AppState>>, req: Request<Body>) -> Response {
    let headers = req.headers().clone();
    let peer = req.extensions().get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip().to_string()).unwrap_or_default();
    let rr: RecoverRequest = match read_json(req).await {
        Ok(v) => v,
        Err(r) => return r,
    };
    let keys = vec![format!("u:{}", rr.username.trim().to_lowercase()), format!("ip:{}", peer)];
    if let Some(secs) = locked_for(&keys) {
        return error(StatusCode::TOO_MANY_REQUESTS, "too_many_attempts", &format!("Demasiados intentos fallidos. Vuelve a intentarlo en {} s.", secs));
    }
    if let Err(e) = users::validate_password(&rr.new_password) {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "weak_password", &e);
    }
    match users::recover_with_code(&state.db, &rr.username, &rr.code, &rr.new_password).await {
        Ok(user) => {
            register_success(&keys[..1]);
            tracing::info!("🔑 {} restableció su contraseña con un código de recuperación", user.username);
            start_session(&state, &user, &headers).await
        }
        Err(e) => {
            register_failure(&keys);
            error(StatusCode::UNAUTHORIZED, "invalid_recovery", &e)
        }
    }
}

pub async fn recovery_codes_status(State(state): State<Arc<AppState>>) -> Response {
    match current().filter(|i| i.is_person()) {
        Some(me) => Json(serde_json::json!({ "remaining": users::unused_recovery_codes(&state.db, &me.user_id).await })).into_response(),
        None => error(StatusCode::BAD_REQUEST, "no_session", "Solo con sesión de usuario"),
    }
}

#[derive(Deserialize)]
pub struct RegenerateCodesRequest {
    pub current_password: String,
}

/// Genera códigos nuevos (pide la contraseña actual) e invalida los anteriores.
pub async fn regenerate_recovery_codes(State(state): State<Arc<AppState>>, Json(req): Json<RegenerateCodesRequest>) -> Response {
    let Some(me) = current().filter(|i| i.is_person()) else {
        return error(StatusCode::BAD_REQUEST, "no_session", "Solo con sesión de usuario");
    };
    let Some(user) = users::get_user(&state.db, &me.user_id).await else {
        return error(StatusCode::NOT_FOUND, "not_found", "Usuario no encontrado");
    };
    if users::authenticate(&state.db, &user.username, &req.current_password).await.is_none() {
        return error(StatusCode::UNAUTHORIZED, "invalid_credentials", "La contraseña actual no es correcta");
    }
    match users::regenerate_recovery_codes(&state.db, &me.user_id).await {
        Ok(codes) => Json(serde_json::json!({ "codes": codes })).into_response(),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, "db", &e),
    }
}

// ── tokens de API propios

#[derive(Deserialize)]
pub struct CreateTokenRequest {
    pub name: String,
}

fn token_owner() -> Result<String, Response> {
    match current() {
        Some(i) if matches!(i.via, Via::Session | Via::ApiToken) => Ok(i.user_id),
        _ => Err(error(StatusCode::BAD_REQUEST, "no_user", "Los tokens de API pertenecen a un usuario: inicia sesión")),
    }
}

pub async fn list_tokens(State(state): State<Arc<AppState>>) -> Response {
    let uid = match token_owner() {
        Ok(u) => u,
        Err(r) => return r,
    };
    match users::list_api_tokens(&state.db, Some(&uid)).await {
        Ok(t) => Json(t).into_response(),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, "db", &e),
    }
}

pub async fn create_token(State(state): State<Arc<AppState>>, Json(req): Json<CreateTokenRequest>) -> Response {
    let uid = match token_owner() {
        Ok(u) => u,
        Err(r) => return r,
    };
    match users::create_api_token(&state.db, &uid, &req.name).await {
        Ok((meta, raw)) => (StatusCode::CREATED, Json(serde_json::json!({ "token": raw, "meta": meta }))).into_response(),
        Err(e) => error(StatusCode::UNPROCESSABLE_ENTITY, "invalid", &e),
    }
}

pub async fn revoke_token(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    let uid = match token_owner() {
        Ok(u) => u,
        Err(r) => return r,
    };
    match users::revoke_api_token(&state.db, &id, Some(&uid)).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => error(StatusCode::NOT_FOUND, "not_found", "Token no encontrado"),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, "db", &e),
    }
}

// ── gestión de usuarios (admin)

pub async fn list_users_handler(State(state): State<Arc<AppState>>) -> Response {
    match users::list_users(&state.db).await {
        Ok(u) => Json(u).into_response(),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, "db", &e),
    }
}

#[derive(Deserialize)]
pub struct CreateUserRequest {
    pub username: String,
    pub display_name: String,
    pub email: Option<String>,
    pub role: String,
    /// Si se omite, se genera una contraseña temporal que se devuelve una sola vez.
    pub password: Option<String>,
}

fn temp_password() -> String {
    users::generate_temp_password()
}

pub async fn create_user_handler(State(state): State<Arc<AppState>>, Json(req): Json<CreateUserRequest>) -> Response {
    let Some(role) = Role::parse(&req.role) else {
        return error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_role", "Rol inválido (admin, product_owner, member, viewer)");
    };
    let (password, temporary) = match req.password.filter(|p| !p.is_empty()) {
        Some(p) => (p, false),
        None => (temp_password(), true),
    };
    match users::create_user(
        &state.db,
        users::NewUser {
            username: &req.username,
            display_name: &req.display_name,
            email: req.email.as_deref(),
            password: &password,
            role,
            link_agent_id: None,
            must_change_password: true,
        },
    )
    .await
    {
        Ok(u) => (
            StatusCode::CREATED,
            Json(serde_json::json!({ "user": u, "temporary_password": temporary.then_some(password) })),
        )
            .into_response(),
        Err(e) => error(StatusCode::UNPROCESSABLE_ENTITY, "invalid", &e),
    }
}

#[derive(Deserialize)]
pub struct UpdateUserRequest {
    pub role: Option<String>,
    pub is_active: Option<bool>,
    pub display_name: Option<String>,
    pub email: Option<String>,
}

pub async fn update_user_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(req): Json<UpdateUserRequest>,
) -> Response {
    let role = match req.role.as_deref() {
        Some(r) => match Role::parse(r) {
            Some(r) => Some(r),
            None => return error(StatusCode::UNPROCESSABLE_ENTITY, "invalid_role", "Rol inválido"),
        },
        None => None,
    };
    match users::update_user(&state.db, &id, role, req.is_active, req.display_name.as_deref(), req.email.as_deref()).await {
        Ok(u) => Json(u).into_response(),
        Err(e) => error(StatusCode::UNPROCESSABLE_ENTITY, "invalid", &e),
    }
}

pub async fn reset_user_password_handler(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    let pw = temp_password();
    match users::set_password(&state.db, &id, &pw, true, None).await {
        Ok(()) => Json(serde_json::json!({ "temporary_password": pw })).into_response(),
        Err(e) => error(StatusCode::UNPROCESSABLE_ENTITY, "invalid", &e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_detection() {
        assert!(is_loopback("127.0.0.1"));
        assert!(is_loopback("::1"));
        assert!(is_loopback("[::1]"));
        assert!(is_loopback("localhost"));
        assert!(!is_loopback("0.0.0.0"));
        assert!(!is_loopback("192.168.1.10"));
    }

    #[test]
    fn token_format() {
        assert!(token_is_well_formed(&"a1".repeat(16)));
        assert!(!token_is_well_formed("short"));
        assert!(!token_is_well_formed("has spaces and;semicolons-xx"));
    }

    #[test]
    fn reads_bearer_and_cookies() {
        let mut h = HeaderMap::new();
        h.insert(header::AUTHORIZATION, HeaderValue::from_static("Bearer abc"));
        assert_eq!(bearer(&h).as_deref(), Some("abc"));

        let mut h = HeaderMap::new();
        h.insert(header::COOKIE, HeaderValue::from_static("theme=x; orqestrai_token=xyz; orqestrai_session=s1"));
        assert_eq!(cookie(&h, LEGACY_COOKIE).as_deref(), Some("xyz"));
        assert_eq!(cookie(&h, SESSION_COOKIE).as_deref(), Some("s1"));
    }

    #[test]
    fn exempt_paths() {
        assert!(is_exempt("/auth/status"));
        assert!(is_exempt("/api/auth/login"));
        assert!(is_exempt("/api/auth/setup"));
        assert!(is_exempt("/api/auth/recover"));
        assert!(!is_exempt("/auth/password"));
        assert!(!is_exempt("/projects"));
        assert!(!is_exempt("/api/auth/status/extra"));
    }

    #[test]
    fn constant_time_compare() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"abcd"));
    }

    #[test]
    fn csrf_origin_check() {
        let mut h = HeaderMap::new();
        h.insert(header::HOST, HeaderValue::from_static("localhost:3000"));
        h.insert(header::ORIGIN, HeaderValue::from_static("http://localhost:3000"));
        assert!(!cross_site(&h));
        h.insert(header::ORIGIN, HeaderValue::from_static("https://evil.example"));
        assert!(cross_site(&h));
        let mut h = HeaderMap::new();
        h.insert("sec-fetch-site", HeaderValue::from_static("cross-site"));
        assert!(cross_site(&h));
        assert!(!cross_site(&HeaderMap::new()), "clientes sin navegador (curl) no envían Origin");
    }

    #[test]
    fn lockout_after_free_attempts() {
        let keys = vec![format!("u:test-{}", uuid::Uuid::new_v4())];
        for _ in 0..FREE_ATTEMPTS - 1 {
            register_failure(&keys);
        }
        assert!(locked_for(&keys).is_none());
        register_failure(&keys);
        assert!(locked_for(&keys).is_some());
        register_success(&keys);
        assert!(locked_for(&keys).is_none());
    }
}
