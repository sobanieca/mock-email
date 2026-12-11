//! The SMTP server: one thread per connection, any sender and any recipient,
//! any login (AUTH PLAIN and LOGIN), no TLS. Every message is stored as it
//! arrived, with the envelope added in front (see `message::with_envelope`).

use crate::colors;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::time::Duration;

const MAX_LINE_LENGTH: u64 = 64 * 1024;
const MAX_MESSAGE_SIZE: usize = 25 * 1024 * 1024;
const IDLE_TIMEOUT: Duration = Duration::from_secs(300);

pub fn serve(listener: TcpListener) {
    for stream in listener.incoming().flatten() {
        std::thread::spawn(move || {
            let _ = stream.set_read_timeout(Some(IDLE_TIMEOUT));
            let _ = Session::new(stream).run();
        });
    }
}

#[derive(Default)]
struct Envelope {
    from: Option<String>,
    to: Vec<String>,
}

struct Session<S: Read + Write> {
    reader: BufReader<S>,
    envelope: Envelope,
}

/// The address of `MAIL FROM:<a@b> SIZE=10` or `RCPT TO:<a@b>`.
fn path_argument<'a>(argument: &'a str, prefix: &str) -> Option<&'a str> {
    let head = argument.get(..prefix.len())?;
    if !head.eq_ignore_ascii_case(prefix) {
        return None;
    }
    let rest = argument[prefix.len()..].trim_start();
    let path = match rest.strip_prefix('<') {
        Some(inner) => inner.split('>').next()?,
        None => rest.split_whitespace().next().unwrap_or_default(),
    };
    Some(path.trim())
}

impl<S: Read + Write> Session<S> {
    fn new(stream: S) -> Self {
        Session {
            reader: BufReader::new(stream),
            envelope: Envelope::default(),
        }
    }

    fn reply(&mut self, text: &str) -> io::Result<()> {
        let stream = self.reader.get_mut();
        stream.write_all(text.as_bytes())?;
        stream.write_all(b"\r\n")?;
        stream.flush()
    }

    /// A line without its line break; `None` when the client is gone.
    fn read_line(&mut self) -> io::Result<Option<Vec<u8>>> {
        let mut line = Vec::new();
        self.reader
            .by_ref()
            .take(MAX_LINE_LENGTH)
            .read_until(b'\n', &mut line)?;
        if line.is_empty() {
            return Ok(None);
        }
        if line.last() == Some(&b'\n') {
            line.pop();
        }
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        Ok(Some(line))
    }

    fn run(&mut self) -> io::Result<()> {
        self.reply("220 localhost mock-email ESMTP ready")?;
        while let Some(line) = self.read_line()? {
            let line = String::from_utf8_lossy(&line).into_owned();
            let (verb, argument) = line.split_once(' ').unwrap_or((&line, ""));
            let argument = argument.trim();
            match verb.to_ascii_uppercase().as_str() {
                "EHLO" => self.reply(
                    "250-localhost greets you\r\n250-PIPELINING\r\n250-8BITMIME\r\n250-SMTPUTF8\r\n250-SIZE 26214400\r\n250 AUTH PLAIN LOGIN",
                )?,
                "HELO" => self.reply("250 localhost greets you")?,
                "AUTH" => self.auth(argument)?,
                "MAIL" => match path_argument(argument, "FROM:") {
                    Some(from) => {
                        self.envelope = Envelope {
                            from: Some(from.to_string()),
                            to: Vec::new(),
                        };
                        self.reply("250 OK")?
                    }
                    None => self.reply("501 Syntax: MAIL FROM:<address>")?,
                },
                "RCPT" => match path_argument(argument, "TO:") {
                    _ if self.envelope.from.is_none() => self.reply("503 MAIL FROM first")?,
                    Some(to) if !to.is_empty() => {
                        self.envelope.to.push(to.to_string());
                        self.reply("250 OK")?
                    }
                    _ => self.reply("501 Syntax: RCPT TO:<address>")?,
                },
                "DATA" if self.envelope.to.is_empty() => self.reply("503 RCPT TO first")?,
                "DATA" => self.data()?,
                "RSET" => {
                    self.envelope = Envelope::default();
                    self.reply("250 OK")?
                }
                "NOOP" => self.reply("250 OK")?,
                "VRFY" => self.reply("252 Send some mail, it will be accepted")?,
                "STARTTLS" => self.reply("454 TLS is not available: mock-email is plain SMTP")?,
                "QUIT" => {
                    self.reply("221 Bye")?;
                    return Ok(());
                }
                _ => self.reply("500 Command not recognized")?,
            }
        }
        Ok(())
    }

    /// Every login is accepted: the credentials are read and dropped.
    fn auth(&mut self, argument: &str) -> io::Result<()> {
        let mut parts = argument.split_whitespace();
        let mechanism = parts.next().unwrap_or_default().to_ascii_uppercase();
        let initial = parts.next();
        match mechanism.as_str() {
            "PLAIN" => {
                if initial.is_none() {
                    self.reply("334 ")?;
                    self.read_line()?;
                }
            }
            "LOGIN" => {
                if initial.is_none() {
                    self.reply("334 VXNlcm5hbWU6")?;
                    self.read_line()?;
                }
                self.reply("334 UGFzc3dvcmQ6")?;
                self.read_line()?;
            }
            _ => return self.reply("504 Use AUTH PLAIN or AUTH LOGIN"),
        }
        self.reply("235 Authentication succeeded")
    }

    fn data(&mut self) -> io::Result<()> {
        self.reply("354 End data with <CR><LF>.<CR><LF>")?;
        let mut data = Vec::new();
        let mut too_large = false;
        loop {
            let Some(line) = self.read_line()? else {
                return Ok(());
            };
            if line == b"." {
                break;
            }
            let line = line.strip_prefix(b".").unwrap_or(&line);
            if data.len() + line.len() > MAX_MESSAGE_SIZE {
                too_large = true;
                continue;
            }
            data.extend_from_slice(line);
            data.extend_from_slice(b"\r\n");
        }
        let envelope = std::mem::take(&mut self.envelope);
        if too_large {
            return self.reply("552 The message is larger than 25 MB");
        }
        let from = envelope.from.unwrap_or_default();
        let raw = crate::message::with_envelope(&from, &envelope.to, &data);
        match crate::mailbox::get().save(&raw) {
            Ok(id) => {
                log_received(&id, &raw);
                self.reply(&format!("250 OK: queued as {id}"))
            }
            Err(err) => self.reply(&format!("451 Failed to store the message: {err}")),
        }
    }
}

/// One line in the terminal for each message that arrives.
pub fn log_received(id: &str, raw: &[u8]) {
    let summary = crate::message::summary(id, raw);
    let to = match summary.get("to") {
        Some(crate::json::Value::Array(to)) => to
            .iter()
            .map(crate::json::Value::to_js_string)
            .collect::<Vec<_>>()
            .join(", "),
        _ => String::new(),
    };
    println!(
        "{} {}  {}",
        colors::bold("Received"),
        to,
        summary.get_str("subject").unwrap_or_default()
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    struct Duplex {
        input: Cursor<Vec<u8>>,
        output: Vec<u8>,
    }

    impl Read for Duplex {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.input.read(buf)
        }
    }

    impl Write for Duplex {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.output.write(buf)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn reads_the_addresses_of_the_envelope() {
        assert_eq!(
            path_argument("FROM:<a@b.io> SIZE=10", "FROM:"),
            Some("a@b.io")
        );
        assert_eq!(path_argument("from: <a@b.io>", "FROM:"), Some("a@b.io"));
        assert_eq!(path_argument("TO:a@b.io", "TO:"), Some("a@b.io"));
        assert_eq!(path_argument("FROM:<>", "FROM:"), Some(""));
        assert_eq!(path_argument("TO:<a@b.io>", "FROM:"), None);
    }

    #[test]
    fn accepts_a_message() {
        let dir = std::env::temp_dir().join(format!("mock-email-smtp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::mailbox::init(dir.clone());
        let script = "EHLO test\r\nAUTH PLAIN AGFkYQBzZWNyZXQ=\r\nMAIL FROM:<app@example.com>\r\nRCPT TO:<ada@example.com>\r\nDATA\r\nSubject: Hi\r\n\r\n..dotted\r\n.\r\nQUIT\r\n";
        let mut session = Session::new(Duplex {
            input: Cursor::new(script.as_bytes().to_vec()),
            output: Vec::new(),
        });
        session.run().unwrap();
        let output = String::from_utf8(session.reader.get_ref().output.clone()).unwrap();
        assert!(output.contains("235 Authentication succeeded"), "{output}");
        assert!(output.contains("250 OK: queued as"), "{output}");
        assert!(output.ends_with("221 Bye\r\n"), "{output}");
        let (_, raw) = crate::mailbox::get().read("latest").unwrap();
        assert_eq!(
            String::from_utf8(raw).unwrap(),
            "Return-Path: <app@example.com>\r\nX-Envelope-To: ada@example.com\r\nSubject: Hi\r\n\r\n.dotted\r\n"
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
