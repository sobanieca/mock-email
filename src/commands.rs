//! `mock-email list`, `show` and `delete`: the emails from the command line,
//! for a person or an agent. They read `~/.mock-email/emails` themselves, so
//! the server does not need to run.

use crate::args::take_value;
use crate::json::{self, Object, Value};
use crate::mailbox::{self, Mailbox};
use crate::{message, object, settings};

pub const COMMANDS: [&str; 3] = ["list", "show", "delete"];
pub const DEFAULT_COUNT: usize = 15;

fn open_mailbox() -> Result<Mailbox, String> {
    let dir = settings::emails_dir().ok_or("HOME is not set")?;
    Ok(Mailbox::new(dir, mailbox::KEEP))
}

pub fn execute(command: &str, args: &[String]) -> Result<(), String> {
    let mailbox = open_mailbox()?;
    let output = match command {
        "list" => list(&mailbox, args)?,
        "show" => show(&mailbox, args)?,
        _ => delete(&mailbox, args)?,
    };
    print!("{output}");
    Ok(())
}

fn unknown_option(arg: &str, command: &str) -> String {
    format!("Unknown option '{arg}'. Run 'mock-email help' to see the options of {command}")
}

fn strings(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(items)) => items.iter().map(Value::to_js_string).collect(),
        _ => Vec::new(),
    }
}

fn joined(object: &Object, key: &str) -> String {
    match strings(object.get(key)).join(", ") {
        joined if joined.is_empty() => "-".to_string(),
        joined => joined,
    }
}

/// `2026-12-11 10:15:02 UTC` of `2026-12-11T10:15:02.123Z`.
fn received(object: &Object) -> String {
    let iso = object.get_str("receivedAt").unwrap_or_default();
    let seconds = iso.split('.').next().unwrap_or(iso).trim_end_matches('Z');
    format!("{} UTC", seconds.replacen('T', " ", 1))
}

fn subject(object: &Object) -> &str {
    match object.get_str("subject").unwrap_or_default() {
        "" => "(no subject)",
        subject => subject,
    }
}

struct ListOptions {
    count: usize,
    to: Option<String>,
    json: bool,
}

fn list_options(args: &[String]) -> Result<ListOptions, String> {
    let mut options = ListOptions {
        count: DEFAULT_COUNT,
        to: None,
        json: false,
    };
    let mut index = 0;
    while index < args.len() {
        if let Some(value) = take_value(args, &mut index, "--count", Some("-n")) {
            let value = value?;
            options.count = value
                .parse::<usize>()
                .ok()
                .filter(|count| *count > 0)
                .ok_or_else(|| format!("Invalid count '{value}': a number above 0"))?;
        } else if let Some(value) = take_value(args, &mut index, "--to", None) {
            options.to = Some(value?);
        } else if args[index] == "--json" {
            options.json = true;
        } else {
            return Err(unknown_option(&args[index], "list"));
        }
        index += 1;
    }
    Ok(options)
}

/// The newest emails, `DEFAULT_COUNT` unless `-n` says otherwise.
fn list(mailbox: &Mailbox, args: &[String]) -> Result<String, String> {
    let options = list_options(args)?;
    let all = message::summaries(mailbox, options.to.as_deref());
    let total = all.len();
    let shown: Vec<Object> = all.into_iter().take(options.count).collect();
    if options.json {
        let emails = shown.into_iter().map(Value::Object).collect();
        let body = object! { "emails" => Value::Array(emails), "total" => total as u64 };
        return Ok(format!("{}\n", json::stringify(&Value::Object(body))));
    }
    if shown.is_empty() {
        return Ok(match &options.to {
            Some(to) => format!("No emails to '{to}'.\n"),
            None => format!("No emails yet in {}.\n", mailbox.dir().display()),
        });
    }
    let mut out = String::new();
    for email in &shown {
        out.push_str(&format!(
            "{}  {}  {}\n  From: {}\n  To:   {}\n\n",
            email.get_str("id").unwrap_or_default(),
            received(email),
            subject(email),
            email
                .get_str("from")
                .filter(|from| !from.is_empty())
                .unwrap_or("-"),
            joined(email, "to"),
        ));
    }
    let noun = if total == 1 { "email" } else { "emails" };
    out.push_str(&format!(
        "{} of {total} {noun}, the newest first.",
        shown.len()
    ));
    if shown.len() < total {
        out.push_str(&format!(" Show more with -n {total}."));
    }
    out.push_str(" Read one with: mock-email show <id>\n");
    Ok(out)
}

#[derive(PartialEq)]
enum View {
    Text,
    Raw,
    Html,
    Json,
}

fn show_options(args: &[String]) -> Result<(String, View), String> {
    let mut id = None;
    let mut view = View::Text;
    for arg in args {
        let next = match arg.as_str() {
            "--raw" => View::Raw,
            "--html" => View::Html,
            "--json" => View::Json,
            arg if arg.starts_with('-') => return Err(unknown_option(arg, "show")),
            arg if id.is_none() => {
                id = Some(arg.to_string());
                continue;
            }
            _ => return Err("Usage: mock-email show <id|latest> [--raw|--html|--json]".into()),
        };
        if view != View::Text {
            return Err("Pick one of --raw, --html and --json".to_string());
        }
        view = next;
    }
    Ok((id.unwrap_or_else(|| "latest".to_string()), view))
}

fn bare(address: &str) -> String {
    match address.rsplit_once('<') {
        Some((_, rest)) => rest.trim_end_matches('>').to_lowercase(),
        None => address.to_lowercase(),
    }
}

/// The recipients of the envelope that no header names: the Bcc.
fn hidden_recipients(email: &Object) -> Vec<String> {
    let named: Vec<String> = [strings(email.get("to")), strings(email.get("cc"))]
        .concat()
        .iter()
        .map(|address| bare(address))
        .collect();
    strings(email.get("envelopeTo"))
        .into_iter()
        .filter(|address| !named.contains(&bare(address)))
        .collect()
}

fn text(email: &Object) -> String {
    let id = email.get_str("id").unwrap_or_default();
    let mut fields = vec![
        ("ID", id.to_string()),
        ("Subject", subject(email).to_string()),
        (
            "From",
            email.get_str("from").unwrap_or_default().to_string(),
        ),
        ("To", joined(email, "to")),
        ("Cc", strings(email.get("cc")).join(", ")),
        ("Bcc", hidden_recipients(email).join(", ")),
        ("Reply-To", strings(email.get("replyTo")).join(", ")),
        (
            "Date",
            email.get_str("date").unwrap_or_default().to_string(),
        ),
        ("Received", received(email)),
    ];
    if let Some(Value::Array(files)) = email.get("attachments") {
        let files: Vec<String> = files
            .iter()
            .filter_map(|file| match file {
                Value::Object(file) => Some(format!(
                    "{} ({}, {} bytes)",
                    file.get_str("name").unwrap_or_default(),
                    file.get_str("contentType").unwrap_or_default(),
                    file.get("size")
                        .map(Value::to_js_string)
                        .unwrap_or_default(),
                )),
                _ => None,
            })
            .collect();
        fields.push(("Attachments", files.join(", ")));
    }
    let mut out = String::new();
    for (name, value) in fields.iter().filter(|(_, value)| !value.is_empty()) {
        out.push_str(&format!("{name:<12}{value}\n"));
    }
    let links = strings(email.get("links"));
    if !links.is_empty() {
        out.push_str("\nLinks:\n");
        for link in links {
            out.push_str(&format!("  {link}\n"));
        }
    }
    out.push('\n');
    out.push_str(email.get_str("text").unwrap_or_default().trim_end());
    out.push('\n');
    if email.get("hasHtml") == Some(&Value::Bool(true)) {
        out.push_str(&format!(
            "\n(It has an HTML body too: mock-email show {id} --html)\n"
        ));
    }
    out
}

/// One email: its fields, links and text, or its raw message, HTML or JSON.
fn show(mailbox: &Mailbox, args: &[String]) -> Result<String, String> {
    let (id, view) = show_options(args)?;
    let (id, raw) = mailbox.read(&id).ok_or_else(|| match id.as_str() {
        "latest" => "There are no emails yet".to_string(),
        id => format!("There is no email '{id}'. Run 'mock-email list' to see the ids"),
    })?;
    Ok(match view {
        View::Raw => String::from_utf8_lossy(&raw).into_owned(),
        View::Html => message::html(&raw)
            .map(|html| format!("{}\n", html.trim_end()))
            .ok_or_else(|| format!("The email {id} has no HTML body"))?,
        View::Json => format!(
            "{}\n",
            json::stringify(&Value::Object(message::details(&id, &raw)))
        ),
        View::Text => text(&message::details(&id, &raw)),
    })
}

/// Removes the emails of the given ids (`latest` is the newest one).
fn delete(mailbox: &Mailbox, args: &[String]) -> Result<String, String> {
    if args.is_empty() {
        return Err("Usage: mock-email delete <id|latest>...".to_string());
    }
    if let Some(option) = args.iter().find(|arg| arg.starts_with('-')) {
        return Err(unknown_option(option, "delete"));
    }
    let mut out = String::new();
    for id in args {
        match mailbox.delete(id) {
            Some(id) => out.push_str(&format!("Deleted {id}\n")),
            None => {
                print!("{out}");
                return Err(format!("There is no email '{id}'"));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    fn temp_mailbox(name: &str) -> Mailbox {
        let dir =
            std::env::temp_dir().join(format!("mock-email-commands-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Mailbox::new(dir, mailbox::KEEP)
    }

    fn save(mailbox: &Mailbox, to: &str, subject: &str) -> String {
        let raw = format!(
            "From: App <app@example.com>\r\nTo: {to}\r\nSubject: {subject}\r\n\r\nOpen https://app.test/verify?t={subject}\r\n"
        );
        mailbox.save(raw.as_bytes()).unwrap()
    }

    #[test]
    fn lists_the_newest_first() {
        let mailbox = temp_mailbox("list");
        assert!(list(&mailbox, &[]).unwrap().starts_with("No emails yet"));
        let ids: Vec<String> = (0..20)
            .map(|index| {
                save(
                    &mailbox,
                    &format!("user{index}@example.com"),
                    &index.to_string(),
                )
            })
            .collect();
        let out = list(&mailbox, &[]).unwrap();
        assert!(out.starts_with(&format!("{}  ", ids[19])));
        assert!(out.contains("15 of 20 emails, the newest first. Show more with -n 20."));
        assert!(!out.contains(&ids[4]));
        let out = list(&mailbox, &args(&["-n", "2", "--to", "USER3@"])).unwrap();
        assert!(out.contains(&ids[3]));
        assert!(out.contains("1 of 1 email"));
        let out = list(&mailbox, &args(&["--count=1", "--json"])).unwrap();
        assert!(out.starts_with(&format!("{{\"emails\":[{{\"id\":\"{}\"", ids[19])));
        assert!(out.ends_with(",\"total\":20}\n"));
        assert!(list(&mailbox, &args(&["-n", "0"])).is_err());
        assert!(list(&mailbox, &args(&["--nope"])).is_err());
        let _ = std::fs::remove_dir_all(mailbox.dir());
    }

    #[test]
    fn shows_and_deletes_an_email() {
        let mailbox = temp_mailbox("show");
        assert!(show(&mailbox, &[]).is_err());
        let first = save(&mailbox, "ada@example.com", "first");
        let second = save(&mailbox, "grace@example.com", "second");
        let out = show(&mailbox, &args(&["latest"])).unwrap();
        assert!(out.contains(&format!("ID          {second}\n")));
        assert!(out.contains("Subject     second\n"));
        assert!(out.contains("Links:\n  https://app.test/verify?t=second\n"));
        let out = show(&mailbox, &args(&[&first, "--raw"])).unwrap();
        assert!(out.starts_with("From: App <app@example.com>\r\n"));
        assert!(show(&mailbox, &args(&[&first, "--html"])).is_err());
        assert!(show(&mailbox, &args(&[&first, "--raw", "--json"])).is_err());
        assert!(show(&mailbox, &args(&["1"])).is_err());
        assert_eq!(
            delete(&mailbox, &args(&[&first, "latest"])).unwrap(),
            format!("Deleted {first}\nDeleted {second}\n")
        );
        assert!(delete(&mailbox, &args(&[&first])).is_err());
        assert!(delete(&mailbox, &[]).is_err());
        assert!(mailbox.ids().is_empty());
        let _ = std::fs::remove_dir_all(mailbox.dir());
    }
}
