use axum::{
    body::Body,
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use rust_embed::RustEmbed;
use std::path::Path;

#[derive(RustEmbed)]
#[folder = "frontend/dist/"]
pub struct FrontendAssets;

pub async fn static_handler(uri: axum::http::Uri) -> Response {
    let mut path = uri.path().trim_start_matches('/').to_string();

    if path.is_empty() {
        path = "index.html".to_string();
    }

    // 1. Dynamic disk check: If file exists in frontend/dist on disk, serve directly from disk!
    let dist_dir = Path::new("frontend/dist");
    let disk_file_path = dist_dir.join(&path);
    if disk_file_path.is_file() {
        if let Ok(bytes) = tokio::fs::read(&disk_file_path).await {
            let mime = mime_guess::from_path(&path).first_or_octet_stream();
            let mut builder = Response::builder()
                .header(header::CONTENT_TYPE, HeaderValue::from_str(mime.as_ref()).unwrap());

            // Avoid caching for index.html so changes reflect immediately
            if path == "index.html" {
                builder = builder.header(header::CACHE_CONTROL, HeaderValue::from_static("no-cache, no-store, must-revalidate"));
            }

            return builder.body(Body::from(bytes)).unwrap();
        }
    }

    // 2. Embedded asset check (binary fallback)
    if let Some(content) = FrontendAssets::get(&path) {
        let mime = mime_guess::from_path(&path).first_or_octet_stream();
        let mut builder = Response::builder()
            .header(header::CONTENT_TYPE, HeaderValue::from_str(mime.as_ref()).unwrap());

        if path == "index.html" {
            builder = builder.header(header::CACHE_CONTROL, HeaderValue::from_static("no-cache, no-store, must-revalidate"));
        }

        return builder.body(Body::from(content.data)).unwrap();
    }

    // 3. SPA fallback: Return index.html from disk or embedded
    let disk_index = dist_dir.join("index.html");
    if disk_index.is_file() {
        if let Ok(bytes) = tokio::fs::read(&disk_index).await {
            return Response::builder()
                .header(header::CONTENT_TYPE, HeaderValue::from_static("text/html"))
                .header(header::CACHE_CONTROL, HeaderValue::from_static("no-cache, no-store, must-revalidate"))
                .body(Body::from(bytes))
                .unwrap();
        }
    }

    match FrontendAssets::get("index.html") {
        Some(content) => Response::builder()
            .header(header::CONTENT_TYPE, HeaderValue::from_static("text/html"))
            .header(header::CACHE_CONTROL, HeaderValue::from_static("no-cache, no-store, must-revalidate"))
            .body(Body::from(content.data))
            .unwrap(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
