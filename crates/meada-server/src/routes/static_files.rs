use axum::{
    Router,
    body::Body,
    http::{StatusCode, Uri, header},
    response::Response,
    routing::get,
};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "../../web/dist/"]
struct Assets;

pub fn router() -> Router {
    Router::new().fallback(get(static_handler))
}

async fn static_handler(uri: Uri) -> Result<Response, StatusCode> {
    let path = uri.path().trim_start_matches('/');

    if path.is_empty() {
        return serve("index.html").ok_or(StatusCode::NOT_FOUND);
    }

    if let Some(response) = serve(path) {
        return Ok(response);
    }

    serve("index.html").ok_or(StatusCode::NOT_FOUND)
}

fn serve(path: &str) -> Option<Response> {
    let content = Assets::get(path)?;
    let mime = mime_guess(path);
    let mut response = Response::new(Body::from(content.data.into_owned()));
    response.headers_mut().insert(header::CONTENT_TYPE, mime);
    Some(response)
}

fn mime_guess(path: &str) -> header::HeaderValue {
    let mime = match path.rsplit('.').next() {
        Some("html") => "text/html",
        Some("js") => "application/javascript",
        Some("css") => "text/css",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    };
    header::HeaderValue::from_static(mime)
}
