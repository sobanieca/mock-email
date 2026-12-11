//! The user interface built from `ui/`, embedded into the binary. Any path
//! that is not a file of the build is a page of the app (history routing).

use crate::http::{Body, Request, Response};
use crate::ui_assets::UI_ASSETS;

const IMMUTABLE_CACHE: &str = "public, max-age=31536000, immutable";

fn content_type(asset_path: &str) -> &'static str {
    let extension = asset_path
        .rsplit_once('.')
        .map_or("", |(_, extension)| extension);
    match extension {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "webmanifest" => "application/manifest+json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn asset(asset_path: &str) -> Option<&'static [u8]> {
    UI_ASSETS
        .iter()
        .find(|(path, _)| *path == asset_path)
        .map(|(_, content)| *content)
}

fn asset_response(asset_path: &str, content: &'static [u8]) -> Response {
    let cache_control = if asset_path.starts_with("chunks/") {
        IMMUTABLE_CACHE
    } else {
        "no-cache"
    };
    Response::new(200, Body::Static(content))
        .header("Content-Type", content_type(asset_path))
        .header("Cache-Control", cache_control)
}

pub fn handle(request: &Request) -> Response {
    let asset_path = request.path.trim_start_matches('/');
    if let Some(content) = asset(asset_path).filter(|_| !asset_path.is_empty()) {
        return asset_response(asset_path, content);
    }
    let last_segment = asset_path.rsplit('/').next().unwrap_or_default();
    if last_segment.contains('.') {
        return Response::not_found();
    }
    match asset("index.html") {
        Some(index) => asset_response("index.html", index),
        None => Response::text(
            503,
            "The user interface is not built. Run `cargo build-ui` first.",
        ),
    }
}
