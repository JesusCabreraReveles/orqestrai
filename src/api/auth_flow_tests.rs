//! Flujo completo de autenticación contra el router real (sin red): primer arranque, sesiones,
//! roles, CSRF, tokens de API y cambio de contraseña obligatorio.

use crate::api::{create_router, events::EventBroadcaster};
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use tower::ServiceExt;

struct Resp {
    status: StatusCode,
    cookie: Option<String>,
    json: serde_json::Value,
}

async fn call(app: &Router, method: &str, uri: &str, auth: Option<&str>, body: Option<serde_json::Value>) -> Resp {
    call_with(app, method, uri, auth, body, &[]).await
}

/// `auth`: "cookie:<valor>" o "bearer:<token>".
async fn call_with(
    app: &Router,
    method: &str,
    uri: &str,
    auth: Option<&str>,
    body: Option<serde_json::Value>,
    extra: &[(&str, &str)],
) -> Resp {
    let mut b = Request::builder().method(method).uri(uri).header(header::HOST, "localhost:3000");
    match auth {
        Some(a) if a.starts_with("cookie:") => b = b.header(header::COOKIE, format!("orqestrai_session={}", &a[7..])),
        Some(a) if a.starts_with("bearer:") => b = b.header(header::AUTHORIZATION, format!("Bearer {}", &a[7..])),
        _ => {}
    }
    for (k, v) in extra {
        b = b.header(*k, *v);
    }
    let req = match body {
        Some(j) => b.header(header::CONTENT_TYPE, "application/json").body(Body::from(j.to_string())).unwrap(),
        None => b.body(Body::empty()).unwrap(),
    };
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let cookie = res
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find_map(|c| c.strip_prefix("orqestrai_session=").map(|r| r.split(';').next().unwrap_or("").to_string()))
        .filter(|c| !c.is_empty());
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 20).await.unwrap();
    let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    Resp { status, cookie, json }
}

#[tokio::test]
async fn full_auth_flow() {
    let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    // el dueño ya existe como agente humano con historial (instalación anterior)
    sqlx::query("INSERT INTO agents (id, name, role, provider, model_name) VALUES (?, 'Dueño', 'product_owner', 'human', 'human')")
        .bind(crate::owner::id())
        .execute(&pool)
        .await
        .unwrap();
    let app = create_router(pool.clone(), EventBroadcaster::new());

    // 1. sin usuarios ni token: instalación local abierta, como antes
    assert_eq!(call(&app, "GET", "/api/projects", None, None).await.status, StatusCode::OK);
    let st = call(&app, "GET", "/api/auth/status", None, None).await.json;
    assert_eq!(st["setup_required"], true);
    assert_eq!(st["setup_needs_code"], true, "sin ConnectInfo se trata como remoto");

    // 2. primer arranque: sin código no; con código sí, y queda vinculado al dueño
    let setup = serde_json::json!({ "username": "duena", "display_name": "La Dueña", "password": "Clave-admin-1" });
    assert_eq!(call(&app, "POST", "/api/auth/setup", None, Some(setup.clone())).await.status, StatusCode::FORBIDDEN);
    let mut with_code = setup.clone();
    with_code["setup_code"] = serde_json::json!(crate::api::auth::setup_code().to_lowercase());
    let r = call(&app, "POST", "/api/auth/setup", None, Some(with_code.clone())).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    assert_eq!(r.json["user"]["id"], crate::owner::id(), "conserva la identidad del dueño");
    let admin = format!("cookie:{}", r.cookie.expect("cookie de sesión"));
    assert_eq!(call(&app, "POST", "/api/auth/setup", None, Some(with_code)).await.status, StatusCode::CONFLICT, "solo una vez");

    // 3. ahora todo exige identificarse
    assert_eq!(call(&app, "GET", "/api/projects", None, None).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(call(&app, "GET", "/api/projects", Some(&admin), None).await.status, StatusCode::OK);
    assert_eq!(call(&app, "GET", "/api/projects", Some("cookie:inventada"), None).await.status, StatusCode::UNAUTHORIZED);
    let me = call(&app, "GET", "/api/me", Some(&admin), None).await.json;
    assert_eq!(me["role"], "admin");
    assert_eq!(me["name"], "La Dueña");

    // 4. el admin da de alta a una persona con contraseña temporal
    let r = call(&app, "POST", "/api/users", Some(&admin), Some(serde_json::json!({ "username": "ana", "display_name": "Ana", "role": "member" }))).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);
    let temp = r.json["temporary_password"].as_str().unwrap().to_string();
    let ana_id = r.json["user"]["id"].as_str().unwrap().to_string();

    // 5. login: credenciales malas, luego buenas; debe cambiar la contraseña antes de nada
    assert_eq!(
        call(&app, "POST", "/api/auth/login", None, Some(serde_json::json!({ "username": "ana", "password": "Mala-clave-1" }))).await.status,
        StatusCode::UNAUTHORIZED
    );
    let r = call(&app, "POST", "/api/auth/login", None, Some(serde_json::json!({ "username": "ANA", "password": temp }))).await;
    assert_eq!(r.status, StatusCode::OK);
    let ana = format!("cookie:{}", r.cookie.unwrap());
    let r = call(&app, "GET", "/api/projects", Some(&ana), None).await;
    assert_eq!((r.status, r.json["error"].as_str()), (StatusCode::FORBIDDEN, Some("password_change_required")));
    let r = call(&app, "POST", "/api/auth/password", Some(&ana), Some(serde_json::json!({ "current_password": temp, "new_password": "Clave-de-ana-1" }))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    assert_eq!(call(&app, "GET", "/api/projects", Some(&ana), None).await.status, StatusCode::OK, "la sesión actual sigue");

    // 6. permisos por rol
    let r = call(&app, "POST", "/api/projects", Some(&ana), Some(serde_json::json!({ "name": "X" }))).await;
    assert_eq!((r.status, r.json["required_role"].as_str()), (StatusCode::FORBIDDEN, Some("admin")));
    assert_eq!(call(&app, "GET", "/api/users", Some(&ana), None).await.status, StatusCode::FORBIDDEN);
    assert_eq!(
        call(&app, "PATCH", "/api/projects/p1/invariants/i1", Some(&ana), Some(serde_json::json!({ "status": "active" }))).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(&app, "POST", "/api/projects", Some(&admin), Some(serde_json::json!({ "name": "Proyecto Uno", "description": "d" }))).await.status,
        StatusCode::OK
    );

    // 7. CSRF: una sesión de navegador no acepta mutaciones desde otro origen
    let r = call_with(&app, "POST", "/api/auth/tokens", Some(&ana), Some(serde_json::json!({ "name": "x" })), &[("origin", "https://evil.example")]).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    // 8. tokens de API: actúan como su dueña; revocados dejan de valer
    let r = call(&app, "POST", "/api/auth/tokens", Some(&ana), Some(serde_json::json!({ "name": "script" }))).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);
    let tok = r.json["token"].as_str().unwrap().to_string();
    let tok_id = r.json["meta"]["id"].as_str().unwrap().to_string();
    let bearer = format!("bearer:{}", tok);
    assert_eq!(call(&app, "GET", "/api/me", Some(&bearer), None).await.json["id"], ana_id.as_str());
    assert_eq!(call(&app, "GET", "/api/auth/tokens", Some(&ana), None).await.json.as_array().unwrap().len(), 1);
    assert_eq!(call(&app, "DELETE", &format!("/api/auth/tokens/{}", tok_id), Some(&ana), None).await.status, StatusCode::NO_CONTENT);
    assert_eq!(call(&app, "GET", "/api/projects", Some(&bearer), None).await.status, StatusCode::UNAUTHORIZED);

    // 9. desactivar a una persona cierra su sesión al instante; el último admin está protegido
    let r = call(&app, "PATCH", &format!("/api/users/{}", ana_id), Some(&admin), Some(serde_json::json!({ "is_active": false }))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    assert_eq!(call(&app, "GET", "/api/projects", Some(&ana), None).await.status, StatusCode::UNAUTHORIZED);
    let r = call(&app, "PATCH", &format!("/api/users/{}", crate::owner::id()), Some(&admin), Some(serde_json::json!({ "role": "member" }))).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);

    // 10. una contraseña antigua que no cumple la política obliga a cambiarla al entrar
    let weak = crate::users::hash_password("debil").unwrap();
    sqlx::query("UPDATE users SET password_hash = ? WHERE id = ?").bind(&weak).bind(crate::owner::id()).execute(&pool).await.unwrap();
    let r = call(&app, "POST", "/api/auth/login", None, Some(serde_json::json!({ "username": "duena", "password": "debil" }))).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.json["user"]["must_change_password"], true);
    let weak_session = format!("cookie:{}", r.cookie.unwrap());
    let r = call(&app, "POST", "/api/auth/password", Some(&weak_session), Some(serde_json::json!({ "current_password": "debil", "new_password": "sinreglas" }))).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "la nueva también debe cumplir la política");
    assert!(r.json["message"].as_str().unwrap().contains("mayúscula"));
    let r = call(&app, "POST", "/api/auth/password", Some(&weak_session), Some(serde_json::json!({ "current_password": "debil", "new_password": "Clave-admin-1" }))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    assert_eq!(call(&app, "GET", "/api/projects", Some(&weak_session), None).await.status, StatusCode::OK);

    // 10b. códigos de recuperación: se generan con la contraseña actual y restablecen sin admin
    let r = call(&app, "POST", "/api/auth/recovery-codes", Some(&weak_session), Some(serde_json::json!({ "current_password": "mala" }))).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = call(&app, "POST", "/api/auth/recovery-codes", Some(&weak_session), Some(serde_json::json!({ "current_password": "Clave-admin-1" }))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    let code = r.json["codes"][0].as_str().unwrap().to_string();
    assert_eq!(call(&app, "GET", "/api/auth/recovery-codes", Some(&weak_session), None).await.json["remaining"], 10);
    let r = call(&app, "POST", "/api/auth/recover", None, Some(serde_json::json!({ "username": "duena", "code": code, "new_password": "Recuperada-9" }))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    let recovered = format!("cookie:{}", r.cookie.expect("entra directamente"));
    assert_eq!(call(&app, "GET", "/api/projects", Some(&recovered), None).await.status, StatusCode::OK);
    assert_eq!(call(&app, "GET", "/api/projects", Some(&weak_session), None).await.status, StatusCode::UNAUTHORIZED, "las demás sesiones se cierran");
    let r = call(&app, "POST", "/api/auth/recover", None, Some(serde_json::json!({ "username": "duena", "code": code, "new_password": "Otra-clave-9" }))).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "un solo uso");

    // 11. cambiar la contraseña cerró las otras sesiones; logout funciona aunque la sesión ya no exista
    assert_eq!(call(&app, "GET", "/api/projects", Some(&admin), None).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(call(&app, "POST", "/api/auth/logout", Some(&admin), None).await.status, StatusCode::OK);
    assert_eq!(call(&app, "POST", "/api/auth/logout", Some(&recovered), None).await.status, StatusCode::OK);
    assert_eq!(call(&app, "GET", "/api/projects", Some(&recovered), None).await.status, StatusCode::UNAUTHORIZED);
}
