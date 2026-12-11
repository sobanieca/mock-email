//! `/api/emails`: the list, one message, its raw text and its HTML body,
//! deleting, and sending a message over HTTP.

use super::json_error;
use crate::http::{Body, Request, Response};
use crate::json::Value;
use crate::{mailbox, message, object};

const NOT_FOUND: &str = "There is no such email. It may have been removed";

/// The HTML of a message runs no script and loads no frame: it shows in a
/// sandboxed frame of the user interface.
const HTML_POLICY: &str =
    "default-src 'none'; img-src * data: cid:; style-src * 'unsafe-inline'; font-src * data:";

/// A link of the email opens in a new tab, not in the frame.
const LINKS_IN_A_NEW_TAB: &str = "<base target=\"_blank\">";

pub fn info() -> Response {
    let context = crate::context::get();
    let mailbox = mailbox::get();
    Response::json(
        200,
        object! {
            "version" => crate::VERSION,
            "smtpPort" => u64::from(context.smtp_port),
            "webPort" => u64::from(context.web_port),
            "keep" => mailbox.keep() as u64,
            "folder" => mailbox.dir().display().to_string(),
        },
    )
}

/// `?to=` keeps the messages to that address, any part of it.
pub fn list(request: &Request) -> Response {
    let emails: Vec<Value> =
        message::summaries(mailbox::get(), request.query_value("to").as_deref())
            .into_iter()
            .map(Value::Object)
            .collect();
    Response::json(200, object! { "emails" => Value::Array(emails) })
}

pub fn get(id: &str) -> Response {
    match mailbox::get().read(id) {
        Some((id, raw)) => Response::json(200, message::details(&id, &raw)),
        None => json_error(404, NOT_FOUND),
    }
}

pub fn raw(id: &str) -> Response {
    match mailbox::get().read(id) {
        Some((_, raw)) => {
            Response::new(200, Body::Bytes(raw)).header("Content-Type", "text/plain; charset=utf-8")
        }
        None => Response::text(404, NOT_FOUND),
    }
}

pub fn html(id: &str) -> Response {
    match mailbox::get()
        .read(id)
        .and_then(|(_, raw)| message::html(&raw))
    {
        Some(html) => Response::new(
            200,
            Body::Bytes(format!("{LINKS_IN_A_NEW_TAB}{html}").into_bytes()),
        )
        .header("Content-Type", "text/html; charset=utf-8")
        .header("Content-Security-Policy", HTML_POLICY),
        None => Response::text(404, NOT_FOUND),
    }
}

pub fn delete(id: &str) -> Response {
    match mailbox::get().delete(id) {
        Some(id) => Response::json(200, object! { "ok" => true, "id" => id }),
        None => json_error(404, NOT_FOUND),
    }
}

pub fn clear() -> Response {
    let removed = mailbox::get().clear() as u64;
    Response::json(200, object! { "ok" => true, "removed" => removed })
}

/// A message as JSON (see `message::compose`), or a whole message as
/// `message/rfc822` or `text/plain`.
pub fn send(request: &Request) -> Response {
    let content_type = request
        .header("content-type")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let raw =
        if content_type.starts_with("message/rfc822") || content_type.starts_with("text/plain") {
            Ok(request.body.clone())
        } else {
            request
                .json()
                .and_then(|body| message::compose(&body, &crate::time::now_millis().to_string()))
        };
    let raw = match raw {
        Ok(raw) if !raw.is_empty() => raw,
        Ok(_) => return json_error(400, "The message is empty"),
        Err(message) => return json_error(400, message),
    };
    match mailbox::get().save(&raw) {
        Ok(id) => {
            crate::smtp::log_received(&id, &raw);
            Response::json(201, object! { "ok" => true, "id" => id })
        }
        Err(err) => json_error(500, format!("Failed to store the message: {err}")),
    }
}
