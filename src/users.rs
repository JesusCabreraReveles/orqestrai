//! Usuarios humanos, sesiones de la UI y tokens de API.
//!
//! - Contraseñas con Argon2id (parámetros por defecto de la crate: 19 MiB, t=2, p=1).
//! - Sesiones y tokens: valor aleatorio de 32 bytes que solo conoce el cliente; en la BD se guarda su
//!   SHA-256, así que un volcado de la BD no permite suplantar a nadie.
//! - `users.id` coincide con el id del agente humano (`agents.provider = 'human'`) que lo representa.
//!
//! Lo usan la API (login, sesiones, gestión de usuarios) y la CLI (`orqestrai user ...`).

use aes_gcm::aead::{rand_core::RngCore, OsRng};
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use std::sync::OnceLock;

pub const MIN_PASSWORD_LEN: usize = 8;
/// Una sesión caduca tras este tiempo sin uso…
pub const SESSION_IDLE_SECS: i64 = 7 * 24 * 3600;
/// …y en todo caso tras este tiempo desde el login.
pub const SESSION_ABSOLUTE_SECS: i64 = 30 * 24 * 3600;
/// `last_seen_at` se actualiza como mucho una vez por este intervalo (evita una escritura por petición).
const SESSION_TOUCH_SECS: i64 = 300;
pub const API_TOKEN_PREFIX: &str = "oqa_";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Viewer,
    Member,
    ProductOwner,
    Admin,
}

impl Role {
    pub fn parse(s: &str) -> Option<Role> {
        match s.trim().to_lowercase().as_str() {
            "admin" => Some(Role::Admin),
            "product_owner" | "po" => Some(Role::ProductOwner),
            "member" => Some(Role::Member),
            "viewer" => Some(Role::Viewer),
            _ => None,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            Role::Admin => "admin",
            Role::ProductOwner => "product_owner",
            Role::Member => "member",
            Role::Viewer => "viewer",
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            Role::Admin => "Administrador",
            Role::ProductOwner => "Product Owner",
            Role::Member => "Miembro",
            Role::Viewer => "Lector",
        }
    }
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct User {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub email: Option<String>,
    pub role: String,
    pub is_active: bool,
    pub must_change_password: bool,
    pub created_at: String,
    pub last_login_at: Option<String>,
}

impl User {
    pub fn role(&self) -> Role {
        Role::parse(&self.role).unwrap_or(Role::Viewer)
    }
}

const USER_COLS: &str = "id, username, display_name, email, role, is_active, must_change_password, created_at, last_login_at";

// ───────────────────────── contraseñas ─────────────────────────

/// Reglas que incumple una contraseña (vacío = válida). Mismas reglas que muestra la UI.
pub fn password_policy_violations(pw: &str) -> Vec<String> {
    let mut v = Vec::new();
    if pw.chars().count() < MIN_PASSWORD_LEN {
        v.push(format!("al menos {} caracteres", MIN_PASSWORD_LEN));
    }
    if !pw.chars().any(|c| c.is_uppercase()) {
        v.push("una letra mayúscula".to_string());
    }
    if !pw.chars().any(|c| c.is_ascii_digit()) {
        v.push("un número".to_string());
    }
    if !pw.chars().any(|c| !c.is_alphanumeric() && !c.is_whitespace()) {
        v.push("un carácter especial (p. ej. ! @ # $ % - _)".to_string());
    }
    v
}

pub fn validate_password(pw: &str) -> Result<(), String> {
    let v = password_policy_violations(pw);
    if v.is_empty() {
        Ok(())
    } else {
        Err(format!("La contraseña debe incluir {}", join_es(&v)))
    }
}

/// "a, b y c"
fn join_es(items: &[String]) -> String {
    match items.len() {
        0 => String::new(),
        1 => items[0].clone(),
        n => format!("{} y {}", items[..n - 1].join(", "), items[n - 1]),
    }
}

/// Contraseña temporal aleatoria (16 caracteres) que cumple la política.
pub fn generate_temp_password() -> String {
    const UPPER: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
    const LOWER: &[u8] = b"abcdefghijkmnopqrstuvwxyz";
    const DIGIT: &[u8] = b"23456789";
    const SPECIAL: &[u8] = b"!@#$%-_+=?";
    let mut rnd = [0u8; 32];
    OsRng.fill_bytes(&mut rnd);
    let all: Vec<u8> = [UPPER, LOWER, DIGIT, SPECIAL].concat();
    let mut out: Vec<u8> = vec![
        UPPER[rnd[0] as usize % UPPER.len()],
        LOWER[rnd[1] as usize % LOWER.len()],
        DIGIT[rnd[2] as usize % DIGIT.len()],
        SPECIAL[rnd[3] as usize % SPECIAL.len()],
    ];
    for b in &rnd[4..16] {
        out.push(all[*b as usize % all.len()]);
    }
    // baraja (Fisher-Yates) para que las clases obligatorias no queden siempre al principio
    for i in (1..out.len()).rev() {
        let j = rnd[16 + (i % 16)] as usize % (i + 1);
        out.swap(i, j);
    }
    String::from_utf8(out).unwrap_or_default()
}

pub fn hash_password(pw: &str) -> Result<String, String> {
    let mut salt = [0u8; 16];
    OsRng.fill_bytes(&mut salt);
    let salt = SaltString::encode_b64(&salt).map_err(|e| e.to_string())?;
    Argon2::default()
        .hash_password(pw.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| e.to_string())
}

pub fn verify_password(hash: &str, pw: &str) -> bool {
    PasswordHash::new(hash)
        .map(|parsed| Argon2::default().verify_password(pw.as_bytes(), &parsed).is_ok())
        .unwrap_or(false)
}

/// Hash de relleno: con un usuario inexistente se verifica contra él, para que el tiempo de respuesta
/// no revele qué usuarios existen.
fn dummy_hash() -> &'static str {
    static H: OnceLock<String> = OnceLock::new();
    H.get_or_init(|| hash_password("Orqestrai-dummy-1!").unwrap_or_default())
}

// ───────────────────────── tokens aleatorios ─────────────────────────

pub fn random_token(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    OsRng.fill_bytes(&mut buf);
    hex::encode(buf)
}

pub fn sha256_hex(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

// ───────────────────────── usuarios ─────────────────────────

fn normalize_username(u: &str) -> Result<String, String> {
    let u = u.trim().to_lowercase();
    if u.len() < 2 || u.len() > 40 {
        return Err("El usuario debe tener entre 2 y 40 caracteres".into());
    }
    if !u.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '@')) {
        return Err("El usuario solo admite letras, números y . _ - @".into());
    }
    Ok(u)
}

pub async fn count_users(pool: &SqlitePool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM users").fetch_one(pool).await.unwrap_or(0)
}

pub async fn get_user(pool: &SqlitePool, id: &str) -> Option<User> {
    sqlx::query_as::<_, User>(&format!("SELECT {} FROM users WHERE id = ?", USER_COLS))
        .bind(id)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
}

pub async fn list_users(pool: &SqlitePool) -> Result<Vec<User>, String> {
    sqlx::query_as::<_, User>(&format!("SELECT {} FROM users ORDER BY is_active DESC, display_name", USER_COLS))
        .fetch_all(pool)
        .await
        .map_err(|e| e.to_string())
}

pub struct NewUser<'a> {
    pub username: &'a str,
    pub display_name: &'a str,
    pub email: Option<&'a str>,
    pub password: &'a str,
    pub role: Role,
    /// Id del agente humano existente al que se vincula la cuenta (p. ej. el dueño de la instalación).
    pub link_agent_id: Option<&'a str>,
    pub must_change_password: bool,
}

/// Crea el usuario y, si hace falta, el agente humano que lo representa en el equipo.
pub async fn create_user(pool: &SqlitePool, nu: NewUser<'_>) -> Result<User, String> {
    let username = normalize_username(nu.username)?;
    let display_name = nu.display_name.trim();
    if display_name.is_empty() {
        return Err("El nombre visible es obligatorio".into());
    }
    validate_password(nu.password)?;
    let taken: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE username = ?")
        .bind(&username)
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;
    if taken > 0 {
        return Err(format!("El usuario '{}' ya existe", username));
    }

    let id = match nu.link_agent_id {
        Some(a) => {
            let provider: Option<String> = sqlx::query_scalar("SELECT provider FROM agents WHERE id = ?")
                .bind(a)
                .fetch_optional(pool)
                .await
                .map_err(|e| e.to_string())?;
            match provider.as_deref() {
                Some("human") | None => {}
                Some(_) => return Err(format!("'{}' es un agente de IA; solo se puede vincular a un agente humano", a)),
            }
            let linked: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE id = ?")
                .bind(a)
                .fetch_one(pool)
                .await
                .map_err(|e| e.to_string())?;
            if linked > 0 {
                return Err(format!("'{}' ya tiene una cuenta", a));
            }
            a.to_string()
        }
        None => format!("user-{}", &uuid::Uuid::new_v4().to_string()[..8]),
    };

    let hash = hash_password(nu.password)?;
    let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
    // El agente humano: rol 'human' para que el runner nunca lo elija como developer/QA/etc.
    sqlx::query(
        "INSERT INTO agents (id, project_id, name, role, provider, model_name, status)
         VALUES (?, NULL, ?, 'human', 'human', 'human', 'active')
         ON CONFLICT(id) DO NOTHING",
    )
    .bind(&id)
    .bind(display_name)
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;
    sqlx::query(
        "INSERT INTO users (id, username, display_name, email, password_hash, role, must_change_password)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&username)
    .bind(display_name)
    .bind(nu.email.map(str::trim).filter(|e| !e.is_empty()))
    .bind(&hash)
    .bind(nu.role.as_str())
    .bind(nu.must_change_password)
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;
    tx.commit().await.map_err(|e| e.to_string())?;
    get_user(pool, &id).await.ok_or_else(|| "No se pudo leer el usuario creado".into())
}

/// Comprueba usuario y contraseña. Mismo coste si el usuario no existe o está desactivado.
pub async fn authenticate(pool: &SqlitePool, username: &str, password: &str) -> Option<User> {
    let username = username.trim().to_lowercase();
    let row: Option<(String, String, bool)> =
        sqlx::query_as("SELECT id, password_hash, is_active FROM users WHERE username = ?")
            .bind(&username)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten();
    let (id, hash, active) = match row {
        Some(r) => r,
        None => {
            let _ = verify_password(dummy_hash(), password);
            return None;
        }
    };
    if !verify_password(&hash, password) || !active {
        return None;
    }
    let _ = sqlx::query("UPDATE users SET last_login_at = strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id = ?")
        .bind(&id)
        .execute(pool)
        .await;
    get_user(pool, &id).await
}

/// Cambia la contraseña y cierra todas las sesiones del usuario (salvo `keep_session`, la actual).
pub async fn set_password(
    pool: &SqlitePool,
    user_id: &str,
    password: &str,
    must_change: bool,
    keep_session: Option<&str>,
) -> Result<(), String> {
    validate_password(password)?;
    let hash = hash_password(password)?;
    let r = sqlx::query(
        "UPDATE users SET password_hash = ?, must_change_password = ?, updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id = ?",
    )
    .bind(&hash)
    .bind(must_change)
    .bind(user_id)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;
    if r.rows_affected() == 0 {
        return Err("Usuario no encontrado".into());
    }
    let keep = keep_session.map(sha256_hex).unwrap_or_default();
    let _ = sqlx::query("DELETE FROM user_sessions WHERE user_id = ? AND token_hash != ?")
        .bind(user_id)
        .bind(keep)
        .execute(pool)
        .await;
    Ok(())
}

async fn active_admins(pool: &SqlitePool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE role = 'admin' AND is_active = 1")
        .fetch_one(pool)
        .await
        .unwrap_or(0)
}

/// Cambia rol y/o estado. Nunca deja la instalación sin un administrador activo.
pub async fn update_user(
    pool: &SqlitePool,
    user_id: &str,
    role: Option<Role>,
    is_active: Option<bool>,
    display_name: Option<&str>,
    email: Option<&str>,
) -> Result<User, String> {
    let current = get_user(pool, user_id).await.ok_or("Usuario no encontrado")?;
    let was_active_admin = current.role() == Role::Admin && current.is_active;
    let stays_admin = role.map_or(current.role() == Role::Admin, |r| r == Role::Admin) && is_active.unwrap_or(current.is_active);
    if was_active_admin && !stays_admin && active_admins(pool).await <= 1 {
        return Err("No se puede degradar ni desactivar al último administrador".into());
    }
    if let Some(r) = role {
        sqlx::query("UPDATE users SET role = ? WHERE id = ?").bind(r.as_str()).bind(user_id).execute(pool).await.map_err(|e| e.to_string())?;
    }
    if let Some(a) = is_active {
        sqlx::query("UPDATE users SET is_active = ? WHERE id = ?").bind(a).bind(user_id).execute(pool).await.map_err(|e| e.to_string())?;
        if !a {
            revoke_all_sessions(pool, user_id).await;
            let _ = sqlx::query("UPDATE api_tokens SET revoked_at = strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE user_id = ? AND revoked_at IS NULL")
                .bind(user_id)
                .execute(pool)
                .await;
        }
    }
    if let Some(n) = display_name.map(str::trim).filter(|n| !n.is_empty()) {
        sqlx::query("UPDATE users SET display_name = ? WHERE id = ?").bind(n).bind(user_id).execute(pool).await.map_err(|e| e.to_string())?;
        let _ = sqlx::query("UPDATE agents SET name = ? WHERE id = ? AND provider = 'human'").bind(n).bind(user_id).execute(pool).await;
    }
    if let Some(e) = email {
        let e = e.trim();
        sqlx::query("UPDATE users SET email = ? WHERE id = ?").bind((!e.is_empty()).then_some(e)).bind(user_id).execute(pool).await.map_err(|e| e.to_string())?;
    }
    let _ = sqlx::query("UPDATE users SET updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id = ?").bind(user_id).execute(pool).await;
    get_user(pool, user_id).await.ok_or_else(|| "Usuario no encontrado".into())
}

// ───────────────────────── sesiones ─────────────────────────

/// Crea una sesión y devuelve el token en claro (va a la cookie; no se guarda).
pub async fn create_session(pool: &SqlitePool, user_id: &str, user_agent: Option<&str>) -> Result<String, String> {
    let token = random_token(32);
    let t = now();
    sqlx::query("INSERT INTO user_sessions (token_hash, user_id, created_at, last_seen_at, expires_at, user_agent) VALUES (?, ?, ?, ?, ?, ?)")
        .bind(sha256_hex(&token))
        .bind(user_id)
        .bind(t)
        .bind(t)
        .bind(t + SESSION_ABSOLUTE_SECS)
        .bind(user_agent.map(|u| u.chars().take(200).collect::<String>()))
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
    // limpieza oportunista de sesiones caducadas
    let _ = sqlx::query("DELETE FROM user_sessions WHERE expires_at < ? OR last_seen_at < ?")
        .bind(t)
        .bind(t - SESSION_IDLE_SECS)
        .execute(pool)
        .await;
    Ok(token)
}

/// Usuario de una sesión válida (activa, no caducada, usuario activo). Renueva `last_seen_at`.
pub async fn resolve_session(pool: &SqlitePool, token: &str) -> Option<User> {
    let h = sha256_hex(token);
    let (user_id, last_seen, expires): (String, i64, i64) =
        sqlx::query_as("SELECT user_id, last_seen_at, expires_at FROM user_sessions WHERE token_hash = ?")
            .bind(&h)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten()?;
    let t = now();
    if t >= expires || t - last_seen >= SESSION_IDLE_SECS {
        let _ = sqlx::query("DELETE FROM user_sessions WHERE token_hash = ?").bind(&h).execute(pool).await;
        return None;
    }
    let user = get_user(pool, &user_id).await.filter(|u| u.is_active)?;
    if t - last_seen >= SESSION_TOUCH_SECS {
        let _ = sqlx::query("UPDATE user_sessions SET last_seen_at = ? WHERE token_hash = ?").bind(t).bind(&h).execute(pool).await;
    }
    Some(user)
}

pub async fn delete_session(pool: &SqlitePool, token: &str) {
    let _ = sqlx::query("DELETE FROM user_sessions WHERE token_hash = ?").bind(sha256_hex(token)).execute(pool).await;
}

pub async fn revoke_all_sessions(pool: &SqlitePool, user_id: &str) {
    let _ = sqlx::query("DELETE FROM user_sessions WHERE user_id = ?").bind(user_id).execute(pool).await;
}

// ───────────────────────── códigos de recuperación ─────────────────────────

pub const RECOVERY_CODE_COUNT: usize = 10;

/// "abcd-1234" / "ABCD1234" -> "ABCD1234"
fn normalize_recovery_code(c: &str) -> String {
    c.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_uppercase()
}

/// Genera códigos nuevos (formato `XXXX-XXXX`) e invalida los anteriores. Devuelve los códigos en
/// claro: solo se muestran esta vez.
pub async fn regenerate_recovery_codes(pool: &SqlitePool, user_id: &str) -> Result<Vec<String>, String> {
    // sin 0/O ni 1/I para que no se confundan al copiarlos a mano
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut codes = Vec::with_capacity(RECOVERY_CODE_COUNT);
    for _ in 0..RECOVERY_CODE_COUNT {
        let mut rnd = [0u8; 8];
        OsRng.fill_bytes(&mut rnd);
        let raw: String = rnd.iter().map(|b| ALPHABET[*b as usize % ALPHABET.len()] as char).collect();
        codes.push(format!("{}-{}", &raw[..4], &raw[4..]));
    }
    let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
    sqlx::query("DELETE FROM user_recovery_codes WHERE user_id = ?").bind(user_id).execute(&mut *tx).await.map_err(|e| e.to_string())?;
    for c in &codes {
        sqlx::query("INSERT INTO user_recovery_codes (code_hash, user_id) VALUES (?, ?)")
            .bind(sha256_hex(&normalize_recovery_code(c)))
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;
    }
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(codes)
}

pub async fn unused_recovery_codes(pool: &SqlitePool, user_id: &str) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM user_recovery_codes WHERE user_id = ? AND used_at IS NULL")
        .bind(user_id)
        .fetch_one(pool)
        .await
        .unwrap_or(0)
}

/// Restablece la contraseña con un código de recuperación (que queda gastado) y cierra todas las
/// sesiones. Error genérico si el usuario o el código no valen, para no revelar cuál falló.
pub async fn recover_with_code(pool: &SqlitePool, username: &str, code: &str, new_password: &str) -> Result<User, String> {
    validate_password(new_password)?;
    const GENERIC: &str = "Usuario o código de recuperación incorrectos";
    let user_id: Option<String> = sqlx::query_scalar("SELECT id FROM users WHERE username = ? AND is_active = 1")
        .bind(username.trim().to_lowercase())
        .fetch_optional(pool)
        .await
        .map_err(|e| e.to_string())?;
    let Some(user_id) = user_id else {
        return Err(GENERIC.into());
    };
    let used = sqlx::query(
        "UPDATE user_recovery_codes SET used_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
         WHERE code_hash = ? AND user_id = ? AND used_at IS NULL",
    )
    .bind(sha256_hex(&normalize_recovery_code(code)))
    .bind(&user_id)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;
    if used.rows_affected() == 0 {
        return Err(GENERIC.into());
    }
    set_password(pool, &user_id, new_password, false, None).await?;
    get_user(pool, &user_id).await.ok_or_else(|| GENERIC.into())
}

// ───────────────────────── tokens de API ─────────────────────────

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct ApiToken {
    pub id: String,
    pub user_id: String,
    pub name: String,
    pub token_prefix: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
    pub revoked_at: Option<String>,
}

/// Crea un token y devuelve (metadatos, token en claro). El valor solo se muestra esta vez.
pub async fn create_api_token(pool: &SqlitePool, user_id: &str, name: &str) -> Result<(ApiToken, String), String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 60 {
        return Err("El nombre del token es obligatorio (máx. 60 caracteres)".into());
    }
    let raw = format!("{}{}", API_TOKEN_PREFIX, random_token(32));
    let id = format!("tok-{}", &uuid::Uuid::new_v4().to_string()[..8]);
    let prefix: String = raw.chars().take(API_TOKEN_PREFIX.len() + 6).collect();
    sqlx::query("INSERT INTO api_tokens (id, user_id, name, token_hash, token_prefix) VALUES (?, ?, ?, ?, ?)")
        .bind(&id)
        .bind(user_id)
        .bind(name)
        .bind(sha256_hex(&raw))
        .bind(&prefix)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
    let meta = sqlx::query_as::<_, ApiToken>("SELECT id, user_id, name, token_prefix, created_at, last_used_at, revoked_at FROM api_tokens WHERE id = ?")
        .bind(&id)
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;
    Ok((meta, raw))
}

pub async fn list_api_tokens(pool: &SqlitePool, user_id: Option<&str>) -> Result<Vec<ApiToken>, String> {
    sqlx::query_as::<_, ApiToken>(
        "SELECT id, user_id, name, token_prefix, created_at, last_used_at, revoked_at FROM api_tokens
         WHERE (?1 IS NULL OR user_id = ?1) ORDER BY revoked_at IS NOT NULL, created_at DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())
}

/// Revoca un token. `owner`: si se indica, solo revoca tokens de ese usuario.
pub async fn revoke_api_token(pool: &SqlitePool, token_id: &str, owner: Option<&str>) -> Result<bool, String> {
    sqlx::query(
        "UPDATE api_tokens SET revoked_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
         WHERE id = ?1 AND revoked_at IS NULL AND (?2 IS NULL OR user_id = ?2)",
    )
    .bind(token_id)
    .bind(owner)
    .execute(pool)
    .await
    .map(|r| r.rows_affected() > 0)
    .map_err(|e| e.to_string())
}

pub async fn resolve_api_token(pool: &SqlitePool, raw: &str) -> Option<User> {
    if !raw.starts_with(API_TOKEN_PREFIX) {
        return None;
    }
    let h = sha256_hex(raw);
    let (id, user_id): (String, String) =
        sqlx::query_as("SELECT id, user_id FROM api_tokens WHERE token_hash = ? AND revoked_at IS NULL")
            .bind(&h)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten()?;
    let user = get_user(pool, &user_id).await.filter(|u| u.is_active)?;
    let _ = sqlx::query(
        "UPDATE api_tokens SET last_used_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')
         WHERE id = ? AND (last_used_at IS NULL OR last_used_at < strftime('%Y-%m-%dT%H:%M:%SZ','now','-5 minutes'))",
    )
    .bind(&id)
    .execute(pool)
    .await;
    Some(user)
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn pool() -> SqlitePool {
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        pool
    }

    fn nu<'a>(username: &'a str, role: Role, link: Option<&'a str>) -> NewUser<'a> {
        NewUser { username, display_name: "Persona", email: None, password: "Una-clave-1", role, link_agent_id: link, must_change_password: false }
    }

    #[test]
    fn password_hashing() {
        let h = hash_password("Una-clave-1").unwrap();
        assert!(h.starts_with("$argon2id$"), "{}", h);
        assert!(verify_password(&h, "Una-clave-1"));
        assert!(!verify_password(&h, "Otra-clave-1"));
        assert_ne!(h, hash_password("Una-clave-1").unwrap(), "sal aleatoria");
        // política: 8+ caracteres, mayúscula, número y carácter especial
        assert!(validate_password("Abcdef1!").is_ok());
        assert!(validate_password("Ab1!").unwrap_err().contains("8 caracteres"));
        assert!(validate_password("abcdefg1!").unwrap_err().contains("mayúscula"));
        assert!(validate_password("Abcdefgh!").unwrap_err().contains("número"));
        assert!(validate_password("Abcdefgh1").unwrap_err().contains("especial"));
        assert_eq!(password_policy_violations("abc").len(), 4);
        assert!(validate_password("Ñandú-2026").is_ok(), "mayúsculas no ASCII también cuentan");
        for _ in 0..50 {
            let t = generate_temp_password();
            assert!(validate_password(&t).is_ok(), "{}", t);
            assert_eq!(t.len(), 16);
        }
        assert!(!verify_password("basura", "x"));
    }

    #[tokio::test]
    async fn users_sessions_and_tokens() {
        let pool = pool().await;
        sqlx::query("INSERT INTO agents (id, name, role, provider, model_name) VALUES ('user-owner','Dueño','product_owner','human','human'), ('agent-ia','IA','developer','anthropic','x')")
            .execute(&pool).await.unwrap();

        // vincular al agente humano existente conserva su id; a un agente de IA, no
        let admin = create_user(&pool, nu("Duena", Role::Admin, Some("user-owner"))).await.unwrap();
        assert_eq!(admin.id, "user-owner");
        assert_eq!(admin.username, "duena");
        assert!(create_user(&pool, nu("otra", Role::Admin, Some("agent-ia"))).await.unwrap_err().contains("agente de IA"));
        assert!(create_user(&pool, nu("DUENA", Role::Member, None)).await.unwrap_err().contains("ya existe"));
        let m = create_user(&pool, nu("miembro", Role::Member, None)).await.unwrap();
        let human_role: String = sqlx::query_scalar("SELECT role FROM agents WHERE id = ?").bind(&m.id).fetch_one(&pool).await.unwrap();
        assert_eq!(human_role, "human", "el runner nunca debe elegir a una persona como agente");

        assert!(authenticate(&pool, "DUENA", "Una-clave-1").await.is_some(), "usuario sin distinguir mayúsculas");
        assert!(authenticate(&pool, "duena", "Mala-clave-1").await.is_none());
        assert!(authenticate(&pool, "nadie", "Una-clave-1").await.is_none());

        // sesiones
        let s1 = create_session(&pool, &m.id, Some("test")).await.unwrap();
        let s2 = create_session(&pool, &m.id, None).await.unwrap();
        assert_eq!(resolve_session(&pool, &s1).await.unwrap().id, m.id);
        let stored: String = sqlx::query_scalar("SELECT token_hash FROM user_sessions LIMIT 1").fetch_one(&pool).await.unwrap();
        assert_ne!(stored, s1, "en la BD solo el hash");
        set_password(&pool, &m.id, "Nueva-clave-2", false, Some(&s1)).await.unwrap();
        assert!(resolve_session(&pool, &s1).await.is_some(), "la sesión actual sigue");
        assert!(resolve_session(&pool, &s2).await.is_none(), "las demás se cierran");
        assert!(authenticate(&pool, "miembro", "Nueva-clave-2").await.is_some());
        // caducidad por inactividad
        sqlx::query("UPDATE user_sessions SET last_seen_at = last_seen_at - ?").bind(SESSION_IDLE_SECS + 1).execute(&pool).await.unwrap();
        assert!(resolve_session(&pool, &s1).await.is_none());

        // códigos de recuperación: un solo uso, los nuevos invalidan los anteriores, cierran sesiones
        let codes = regenerate_recovery_codes(&pool, &m.id).await.unwrap();
        assert_eq!(codes.len(), RECOVERY_CODE_COUNT);
        assert_eq!(unused_recovery_codes(&pool, &m.id).await, 10);
        let s_rec = create_session(&pool, &m.id, None).await.unwrap();
        assert!(recover_with_code(&pool, "miembro", &codes[0], "debil").await.unwrap_err().contains("mayúscula"));
        assert!(recover_with_code(&pool, "miembro", "XXXX-XXXX", "Recuperada-1").await.is_err());
        assert!(recover_with_code(&pool, "duena", &codes[0], "Recuperada-1").await.is_err(), "el código es de otra persona");
        let lower = codes[0].to_lowercase().replace('-', " ");
        assert!(recover_with_code(&pool, "miembro", &lower, "Recuperada-1").await.is_ok(), "sin importar mayúsculas ni guion");
        assert!(resolve_session(&pool, &s_rec).await.is_none(), "cierra las sesiones abiertas");
        assert!(authenticate(&pool, "miembro", "Recuperada-1").await.is_some());
        assert!(recover_with_code(&pool, "miembro", &codes[0], "Recuperada-2").await.is_err(), "un solo uso");
        assert_eq!(unused_recovery_codes(&pool, &m.id).await, 9);
        let again = regenerate_recovery_codes(&pool, &m.id).await.unwrap();
        assert!(recover_with_code(&pool, "miembro", &codes[1], "Recuperada-2").await.is_err(), "los anteriores dejan de valer");
        assert!(recover_with_code(&pool, "miembro", &again[0], "Recuperada-2").await.is_ok());
        set_password(&pool, &m.id, "Nueva-clave-2", false, None).await.unwrap();

        // tokens de API
        let (meta, raw) = create_api_token(&pool, &m.id, "ci").await.unwrap();
        assert!(raw.starts_with(API_TOKEN_PREFIX) && raw.starts_with(&meta.token_prefix));
        assert_eq!(resolve_api_token(&pool, &raw).await.unwrap().id, m.id);
        assert!(!revoke_api_token(&pool, &meta.id, Some("user-owner")).await.unwrap(), "no se revocan tokens ajenos");
        assert!(revoke_api_token(&pool, &meta.id, Some(&m.id)).await.unwrap());
        assert!(resolve_api_token(&pool, &raw).await.is_none());

        // desactivar cierra sesiones y revoca tokens; nunca se queda sin admin
        let s3 = create_session(&pool, &m.id, None).await.unwrap();
        let (_, raw2) = create_api_token(&pool, &m.id, "script").await.unwrap();
        update_user(&pool, &m.id, None, Some(false), None, None).await.unwrap();
        assert!(resolve_session(&pool, &s3).await.is_none());
        assert!(resolve_api_token(&pool, &raw2).await.is_none());
        assert!(authenticate(&pool, "miembro", "Nueva-clave-2").await.is_none(), "desactivado no entra");
        assert!(update_user(&pool, "user-owner", Some(Role::Member), None, None, None).await.unwrap_err().contains("último administrador"));
        assert!(update_user(&pool, "user-owner", None, Some(false), None, None).await.is_err());
        update_user(&pool, &m.id, Some(Role::Admin), Some(true), None, None).await.unwrap();
        assert!(update_user(&pool, "user-owner", Some(Role::ProductOwner), None, None, None).await.is_ok(), "con otro admin sí");
    }
}
