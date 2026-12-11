//! Reading a stored message for the API (with `mail-parser`), and writing a
//! message from the JSON of `POST /api/emails`.

use crate::json::{Object, Value};
use crate::object;
use mail_parser::{AddressList, Message, MessageParser};

/// The header field mock-email adds with the recipients of the envelope, so
/// a Bcc recipient shows too.
pub const ENVELOPE_TO: &str = "X-Envelope-To";

fn parse(raw: &[u8]) -> Message<'_> {
    MessageParser::new()
        .parse(raw)
        .unwrap_or_else(|| MessageParser::new().parse(b"\r\n" as &[u8]).unwrap())
}

fn mailboxes(list: Option<AddressList<'_>>) -> Vec<String> {
    let Some(list) = list else {
        return Vec::new();
    };
    list.mailboxes()
        .filter_map(|mailbox| match (mailbox.name(), mailbox.address()) {
            (Some(name), Some(address)) if !name.is_empty() => Some(format!("{name} <{address}>")),
            (_, Some(address)) => Some(address.to_string()),
            (Some(name), None) => Some(name.to_string()),
            (None, None) => None,
        })
        .collect()
}

fn strings(values: Vec<String>) -> Value {
    Value::Array(values.into_iter().map(Value::String).collect())
}

fn header_text(raw_value: &[u8]) -> String {
    String::from_utf8_lossy(raw_value)
        .split(['\r', '\n'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn envelope_to(message: &Message<'_>) -> Vec<String> {
    message
        .headers()
        .get(ENVELOPE_TO)
        .map(|header| header_text(header.raw_value()))
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|address| !address.is_empty())
        .map(str::to_string)
        .collect()
}

/// The recipients of the To field, else of the envelope.
fn recipients(message: &Message<'_>) -> Vec<String> {
    let to = mailboxes(message.to());
    if to.is_empty() {
        envelope_to(message)
    } else {
        to
    }
}

fn received_at(id: &str) -> String {
    let millis = crate::mailbox::received_millis(id);
    let iso = crate::time::iso(millis / 1000);
    format!("{}.{:03}Z", iso.trim_end_matches('Z'), millis % 1000)
}

/// The fields of the list of the user interface.
pub fn summary(id: &str, raw: &[u8]) -> Object {
    let message = parse(raw);
    object! {
        "id" => id,
        "subject" => message.subject().unwrap_or_default(),
        "from" => mailboxes(message.from()).join(", "),
        "to" => strings(recipients(&message)),
        "receivedAt" => received_at(id),
        "size" => raw.len() as u64,
    }
}

/// The summaries of the messages, the newest first. `to` keeps the messages
/// to that address, any part of it, in any case.
pub fn summaries(mailbox: &crate::mailbox::Mailbox, to: Option<&str>) -> Vec<Object> {
    let to = to.map(str::to_lowercase);
    mailbox
        .ids()
        .iter()
        .filter_map(|id| mailbox.read(id))
        .map(|(id, raw)| summary(&id, &raw))
        .filter(|summary| match (&to, summary.get("to")) {
            (None, _) => true,
            (Some(to), Some(Value::Array(recipients))) => recipients
                .iter()
                .any(|recipient| recipient.to_js_string().to_lowercase().contains(to)),
            _ => false,
        })
        .collect()
}

/// The HTML body, when the message has one written as HTML.
pub fn html(raw: &[u8]) -> Option<String> {
    let message = parse(raw);
    message
        .html_body()
        .find(|part| part.is_content_type("text", "html"))
        .and_then(|part| part.text().map(|text| text.into_owned()))
}

/// Each link once, in order of appearance, with the entities of HTML decoded.
fn push_link(links: &mut Vec<String>, link: &str) {
    let link = link
        .trim()
        .replace("&amp;", "&")
        .replace("&#38;", "&")
        .replace("&#x26;", "&");
    let lower = link.to_ascii_lowercase();
    if (lower.starts_with("http://") || lower.starts_with("https://")) && !links.contains(&link) {
        links.push(link);
    }
}

/// The `href` values of an HTML body that are web links.
fn html_links(html: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut links = Vec::new();
    let mut from = 0;
    while let Some(at) = lower[from..].find("href=") {
        let start = from + at + "href=".len();
        from = start;
        let value = match html[start..].chars().next() {
            Some(quote @ ('"' | '\'')) => html[start + 1..].split(quote).next(),
            _ => html[start..]
                .split(|c: char| c.is_whitespace() || c == '>')
                .next(),
        };
        if let Some(value) = value {
            push_link(&mut links, value);
        }
    }
    links
}

/// The web links written out in a text body.
fn text_links(text: &str) -> Vec<String> {
    let mut links = Vec::new();
    for word in text.split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'')) {
        if let Some(at) = word.find("http://").or_else(|| word.find("https://")) {
            push_link(
                &mut links,
                word[at..].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']']),
            );
        }
    }
    links
}

/// Everything the details pane shows.
pub fn details(id: &str, raw: &[u8]) -> Object {
    let message = parse(raw);
    let text = message
        .text_body()
        .find(|part| part.is_text() && !part.is_content_type("text", "html"))
        .and_then(|part| part.text().map(|text| text.into_owned()))
        .or_else(|| message.body_text(0).map(|text| text.into_owned()))
        .unwrap_or_default();
    let html = message
        .html_body()
        .find(|part| part.is_content_type("text", "html"))
        .and_then(|part| part.text());
    let has_html = html.is_some();
    let links = match &html {
        Some(html) => html_links(html),
        None => text_links(&text),
    };
    let attachments = message
        .attachments()
        .map(|part| {
            let content_type = part
                .content_type()
                .map(|kind| match kind.subtype() {
                    Some(subtype) => format!("{}/{subtype}", kind.ctype()),
                    None => kind.ctype().to_string(),
                })
                .unwrap_or_default();
            Value::Object(object! {
                "name" => part.attachment_name().unwrap_or("unnamed"),
                "contentType" => content_type,
                "size" => part.decoded_len() as u64,
            })
        })
        .collect();
    let headers = message
        .headers()
        .iter()
        .map(|header| {
            Value::Object(object! {
                "name" => header.raw_name(),
                "value" => header_text(header.raw_value()),
            })
        })
        .collect();
    object! {
        "id" => id,
        "subject" => message.subject().unwrap_or_default(),
        "from" => mailboxes(message.from()).join(", "),
        "to" => strings(recipients(&message)),
        "cc" => strings(mailboxes(message.cc())),
        "replyTo" => strings(mailboxes(message.reply_to())),
        "envelopeTo" => strings(envelope_to(&message)),
        "date" => message.date().map(|date| date.to_rfc3339()).unwrap_or_default(),
        "receivedAt" => received_at(id),
        "size" => raw.len() as u64,
        "text" => text,
        "hasHtml" => has_html,
        "links" => strings(links),
        "attachments" => Value::Array(attachments),
        "headers" => Value::Array(headers),
    }
}

/// Adds the sender and the recipients of an SMTP envelope to a message, as a
/// mail server does when it delivers one.
pub fn with_envelope(from: &str, to: &[String], data: &[u8]) -> Vec<u8> {
    let mut raw = format!(
        "Return-Path: <{from}>\r\n{ENVELOPE_TO}: {}\r\n",
        to.join(", ")
    )
    .into_bytes();
    raw.extend_from_slice(data);
    raw
}

fn encode_base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let triple = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for index in 0..4 {
            if index <= chunk.len() {
                out.push(ALPHABET[(triple >> (18 - 6 * index) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// A header value as it may be written: as it is in ASCII, else as an RFC
/// 2047 encoded word.
fn header_value(text: &str) -> String {
    let text = text.replace(['\r', '\n'], " ");
    if text.is_ascii() {
        text
    } else {
        format!("=?UTF-8?B?{}?=", encode_base64(text.as_bytes()))
    }
}

/// `"Name" <email>` of a string, or of `{ email, name }`.
fn address(value: &Value) -> Result<String, String> {
    let (email, name) = match value {
        Value::String(email) => (email.as_str(), None),
        Value::Object(object) => (
            object
                .get_str("email")
                .or_else(|| object.get_str("address"))
                .ok_or("An address object needs an email")?,
            object.get_str("name"),
        ),
        _ => return Err("An address is a string or { email, name }".to_string()),
    };
    let email = email.trim();
    if email.is_empty() || email.contains(['\r', '\n', '<', '>']) {
        return Err(format!("Invalid address '{email}'"));
    }
    Ok(match name.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) if name.is_ascii() => {
            format!("\"{}\" <{email}>", name.replace(['\\', '"'], ""))
        }
        Some(name) => format!("{} <{email}>", header_value(name)),
        None => email.to_string(),
    })
}

fn addresses(body: &Object, key: &str) -> Result<Vec<String>, String> {
    match body.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(values)) => values.iter().map(address).collect(),
        Some(value) => Ok(vec![address(value)?]),
    }
}

fn bare_email(address: &str) -> String {
    match address.rsplit_once('<') {
        Some((_, rest)) => rest.trim_end_matches('>').to_string(),
        None => address.to_string(),
    }
}

fn text_part(content_type: &str, text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\n', "\r\n");
    format!(
        "Content-Type: {content_type}; charset=utf-8\r\nContent-Transfer-Encoding: 8bit\r\n\r\n{text}\r\n"
    )
}

/// The message of the JSON of `POST /api/emails`: `from`, `to`, `cc`, `bcc`
/// and `replyTo` (a string, `{ email, name }`, or a list of them), `subject`,
/// `text`, `html` and `headers` (an object), the shape of the `send_email`
/// binding of Cloudflare Workers and of most email APIs.
pub fn compose(body: &Object, id_hint: &str) -> Result<Vec<u8>, String> {
    let from = addresses(body, "from")?;
    let to = addresses(body, "to")?;
    let cc = addresses(body, "cc")?;
    let bcc = addresses(body, "bcc")?;
    let reply_to = addresses(body, "replyTo").and_then(|list| match list.is_empty() {
        true => addresses(body, "reply_to"),
        false => Ok(list),
    })?;
    if to.is_empty() && cc.is_empty() && bcc.is_empty() {
        return Err("An email needs a recipient: to, cc or bcc".to_string());
    }
    let text = body.get_str("text");
    let html = body.get_str("html");
    let envelope: Vec<String> = to
        .iter()
        .chain(&cc)
        .chain(&bcc)
        .map(|a| bare_email(a))
        .collect();

    let mut head = String::new();
    let mut field = |name: &str, value: &str| head.push_str(&format!("{name}: {value}\r\n"));
    field(ENVELOPE_TO, &envelope.join(", "));
    field(
        "Date",
        &crate::time::rfc5322(crate::time::now_millis() / 1000),
    );
    field("Message-ID", &format!("<{id_hint}@mock-email>"));
    if !from.is_empty() {
        field("From", &from.join(", "));
    }
    if !to.is_empty() {
        field("To", &to.join(", "));
    }
    if !cc.is_empty() {
        field("Cc", &cc.join(", "));
    }
    if !reply_to.is_empty() {
        field("Reply-To", &reply_to.join(", "));
    }
    field(
        "Subject",
        &header_value(body.get_str("subject").unwrap_or_default()),
    );
    if let Some(Value::Object(headers)) = body.get("headers") {
        for (name, value) in headers.iter() {
            let valid_name = !name.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_graphic() && byte != b':');
            if valid_name {
                field(name, &header_value(&value.to_js_string()));
            }
        }
    }
    field("MIME-Version", "1.0");

    let content = match (text, html) {
        (Some(text), Some(html)) => {
            let boundary = format!("mock-email-{id_hint}");
            format!(
                "Content-Type: multipart/alternative; boundary=\"{boundary}\"\r\n\r\n--{boundary}\r\n{}--{boundary}\r\n{}--{boundary}--\r\n",
                text_part("text/plain", text),
                text_part("text/html", html),
            )
        }
        (None, Some(html)) => text_part("text/html", html),
        (text, None) => text_part("text/plain", text.unwrap_or_default()),
    };
    Ok(format!("{head}{content}").into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;

    fn body(text: &str) -> Object {
        match json::parse(text).unwrap() {
            Value::Object(object) => object,
            _ => panic!("not an object"),
        }
    }

    #[test]
    fn composes_and_reads_back_a_message() {
        let raw = compose(
            &body(
                r#"{"from":{"email":"no-reply@acme.com","name":"Acme"},
                "to":"ada@example.com","bcc":["grace@example.com"],
                "replyTo":"support@example.com","subject":"123456 is your code ✓",
                "text":"Your code: 123456","html":"<p>Your code: <b>123456</b></p>"}"#,
            ),
            "1",
        )
        .unwrap();
        let details = details("1765450000123-0001", &raw);
        assert_eq!(details.get_str("subject"), Some("123456 is your code ✓"));
        assert_eq!(details.get_str("from"), Some("Acme <no-reply@acme.com>"));
        assert_eq!(
            details.get("to"),
            Some(&strings(vec!["ada@example.com".into()]))
        );
        assert_eq!(
            details.get("envelopeTo"),
            Some(&strings(vec![
                "ada@example.com".into(),
                "grace@example.com".into()
            ]))
        );
        assert_eq!(details.get_str("text"), Some("Your code: 123456"));
        assert_eq!(details.get("hasHtml"), Some(&Value::Bool(true)));
        assert_eq!(
            html(&raw).as_deref(),
            Some("<p>Your code: <b>123456</b></p>")
        );
        assert_eq!(
            details.get_str("receivedAt"),
            Some("2025-12-11T10:46:40.123Z")
        );
    }

    #[test]
    fn finds_the_links() {
        assert_eq!(
            html_links(
                r##"<a HREF="https://app.test/verify?a=1&amp;b=2">Go</a> <a href='http://x.test'>X</a>
                <a href=https://bare.test/>B</a> <a href="mailto:a@b.io">M</a> <a href="#top">T</a>
                <a href="https://app.test/verify?a=1&amp;b=2">Again</a>"##
            ),
            [
                "https://app.test/verify?a=1&b=2",
                "http://x.test",
                "https://bare.test/"
            ]
        );
        assert_eq!(
            text_links("Open https://app.test/reset?t=42. Or <http://x.test/a>, thanks"),
            ["https://app.test/reset?t=42", "http://x.test/a"]
        );
    }

    #[test]
    fn needs_a_recipient() {
        assert!(compose(&body(r#"{"subject":"Hi"}"#), "1").is_err());
        assert!(compose(&body(r#"{"to":"a@x.io\r\nBcc: b@x.io"}"#), "1").is_err());
    }

    #[test]
    fn falls_back_to_the_envelope_recipients() {
        let raw = with_envelope(
            "app@example.com",
            &["ada@example.com".to_string()],
            b"Subject: Plain\r\n\r\nHello\r\n",
        );
        let summary = summary("1", &raw);
        assert_eq!(
            summary.get("to"),
            Some(&strings(vec!["ada@example.com".into()]))
        );
        assert_eq!(html(&raw), None);
    }
}
