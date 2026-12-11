//! Routing: the API of `/api/emails`, and the user interface as the
//! fallback.

use crate::endpoints::{self, cors, emails};
use crate::http::{Body, Request, Response};

fn method_not_allowed() -> Response {
    Response::text(405, "Method Not Allowed")
}

fn api(request: &Request) -> Option<Response> {
    let method = request.method.as_str();
    let get = matches!(method, "GET" | "HEAD");
    let path = request.path.as_str();
    if path == "/api/info" {
        return Some(if get {
            emails::info()
        } else {
            method_not_allowed()
        });
    }
    if path == "/api/emails" {
        return Some(match method {
            "GET" | "HEAD" => emails::list(request),
            "POST" => emails::send(request),
            "DELETE" => emails::clear(),
            _ => method_not_allowed(),
        });
    }
    let rest = path.strip_prefix("/api/emails/")?;
    let (id, view) = rest.split_once('/').unwrap_or((rest, ""));
    Some(match (method, view) {
        ("GET" | "HEAD", "") => emails::get(id),
        ("GET" | "HEAD", "raw") => emails::raw(id),
        ("GET" | "HEAD", "html") => emails::html(id),
        ("DELETE", "") => emails::delete(id),
        (_, "" | "raw" | "html") => method_not_allowed(),
        _ => Response::not_found(),
    })
}

pub fn handle(request: &Request) -> Response {
    if request.method == "OPTIONS" {
        return cors(Response::new(204, Body::Empty)).header("Access-Control-Max-Age", "86400");
    }
    if let Some(response) = api(request) {
        return cors(response).header("Cache-Control", "no-store");
    }
    if request.path.starts_with("/api/") {
        return endpoints::json_error(404, "Not found");
    }
    match request.method.as_str() {
        "GET" | "HEAD" => endpoints::ui_app::handle(request),
        _ => method_not_allowed(),
    }
}
