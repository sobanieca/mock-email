//! The endpoints, routed in `src/app.rs`.

pub mod emails;
pub mod ui_app;

use crate::http::Response;
use crate::object;

pub fn json_error(status: u16, message: impl Into<String>) -> Response {
    Response::json(
        status,
        object! { "ok" => false, "message" => message.into() },
    )
}

/// The API answers any origin: an app in the browser may send its emails
/// here too.
pub fn cors(response: Response) -> Response {
    response
        .header("Access-Control-Allow-Origin", "*")
        .header("Access-Control-Allow-Headers", "content-type")
        .header("Access-Control-Allow-Methods", "GET, POST, DELETE, OPTIONS")
}
