# mock-email

A local SMTP server for testing the emails of an app. It keeps the last 100 messages it receives
and shows them in a web page; it never sends one on. Your coding agent reads them too, with
`mock-email list` and `mock-email show`. A single binary, in the spirit of
[mock-sso](https://github.com/sobanieca/mock-sso).

```bash
mock-email                 # SMTP on 127.0.0.1:1025, the web page on http://localhost:8025
mock-email -s 2525 -p 9025 # other ports
mock-email list            # the newest 15 emails (-n 50 for more)
mock-email show latest     # one email: fields, links and text
mock-email skill --init    # a skill for Claude Code, Codex and Cursor
```

- **SMTP** on `127.0.0.1:1025`: any sender, any recipient, any login (AUTH PLAIN or LOGIN), no TLS.
- **HTTP** on `localhost:8025`: `POST /api/emails` takes an email as JSON, for apps that cannot
  speak SMTP (a Cloudflare Worker, a serverless function, a test).
- **Web page** on `http://localhost:8025`: the emails on the left, the open one on the right
  (fields, HTML and text body), Raw (the message as it arrived, with Copy all), Delete and Delete
  all. An email you have not opened yet is marked New; Read all marks them all read. The browser
  keeps what you read (`localStorage`).
- **Command line**: `list`, `show` and `delete` read the folder directly, so they work whether the
  server runs or not.
- **Storage**: one `<id>.eml` file per email in `~/.mock-email/emails`, exactly as it arrived, with
  `Return-Path` and `X-Envelope-To` (the envelope recipients, so a Bcc shows) added in front. Only
  the newest 100 stay: each new one removes the oldest, so there is nothing to clean up.

## Installation

`mock-email` is a single binary for Linux and macOS (x64 and arm64) and Android (arm64, in Termux). No runtime is needed.

### Option 1: Quick Install Script (Recommended)

```bash
curl -fsSL adam.sobaniec.com/mock-email/install.sh | bash
```

This script detects your OS and architecture and installs the binary to `~/.mock-email/bin`, with
no `sudo` needed. If that folder is not on your `PATH`, the script asks to add it in your shell's
startup file (`~/.bashrc`, `~/.zshrc`, fish's `conf.d` or `~/.profile`). Set
`MOCK_EMAIL_NO_MODIFY_PATH=1` to leave the file unchanged. Run as root, the script installs to
`/usr/local/bin`.

Or install to another folder: set `INSTALL_DIR`:

```bash
curl -fsSL adam.sobaniec.com/mock-email/install.sh | INSTALL_DIR=~/.local/bin bash
```

### Option 2: Manual Binary Installation

Download the latest binary for your operating system from the
[releases page](https://github.com/sobanieca/mock-email/releases/latest):

**Example for Linux x64:**

```bash
curl -L -o mock-email https://github.com/sobanieca/mock-email/releases/latest/download/mock-email-linux-x64
chmod +x mock-email
sudo mv mock-email /usr/local/bin/
```

Available binaries: `mock-email-linux-x64`, `mock-email-linux-arm64`, `mock-email-macos-x64`,
`mock-email-macos-arm64`, `mock-email-android-arm64`

### Update

```bash
mock-email update
```

This downloads the latest release and replaces the binary. If `mock-email` is installed in a system
directory (like `/usr/local/bin`) run `sudo mock-email update`. It also rewrites the skills that
`mock-email skill --init` wrote. `mock-email` checks for new versions once a day and prints a
notice when one is available (set `MOCK_EMAIL_NO_UPDATE_CHECK=1` to disable it).

## Connect an app

Any SMTP client: host `127.0.0.1`, port `1025`, no TLS and no STARTTLS, any user and password or
none. Prefer `127.0.0.1` to `localhost`, which may resolve to `::1`: mock-email listens on IPv4
only. Set it in the local development configuration of the app only.

| Stack                | Local setting                                                                                             |
| -------------------- | --------------------------------------------------------------------------------------------------------- |
| Node.js (Nodemailer) | `nodemailer.createTransport({ host: '127.0.0.1', port: 1025, secure: false })`                            |
| A URL setting        | `SMTP_URL=smtp://127.0.0.1:1025`                                                                          |
| Django               | `EMAIL_HOST = '127.0.0.1'`, `EMAIL_PORT = 1025`, `EMAIL_USE_TLS = False`                                  |
| Rails                | `config.action_mailer.delivery_method = :smtp` and `smtp_settings = { address: '127.0.0.1', port: 1025 }` |
| Laravel (`.env`)     | `MAIL_MAILER=smtp`, `MAIL_HOST=127.0.0.1`, `MAIL_PORT=1025`                                               |
| Spring Boot          | `spring.mail.host=127.0.0.1`, `spring.mail.port=1025`                                                     |
| .NET (MailKit)       | `client.Connect("127.0.0.1", 1025, SecureSocketOptions.None)`                                             |
| Python (`smtplib`)   | `smtplib.SMTP('127.0.0.1', 1025)`                                                                         |
| Go (`net/smtp`)      | `smtp.SendMail("127.0.0.1:1025", nil, from, to, msg)`                                                     |

An app in a container cannot reach mock-email on the host's `127.0.0.1`.

An app that sends through an HTTP API posts the same message to mock-email:

```bash
curl -X POST http://localhost:8025/api/emails -H 'content-type: application/json' -d '{
  "from": { "email": "no-reply@example.com", "name": "Example" },
  "to": "ada@example.com",
  "subject": "123456 is your code",
  "text": "Your code: 123456",
  "html": "<p>Your code: <b>123456</b></p>"
}'
```

`from`, `to`, `cc`, `bcc` and `replyTo` take `"a@b.io"`, `{ email, name }` or a list of them;
`headers` is an object of extra header fields. That is the shape of the `send_email` binding of
Cloudflare Workers (`env.EMAIL.send(message)`), so a Worker in `wrangler dev` can send the very same
object:

```js
// In local development, with MOCK_EMAIL_URL=http://localhost:8025 in .dev.vars
if (env.MOCK_EMAIL_URL) {
  const response = await fetch(`${env.MOCK_EMAIL_URL}/api/emails`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(message),
  })
  if (!response.ok) throw new Error(`mock-email answered ${response.status}`)
} else {
  await env.EMAIL.send(message)
}
```

A whole message can be posted as `message/rfc822` too.

## Read the emails from the command line

```bash
mock-email list                         # the newest 15: id, time, subject, from, to
mock-email list -n 50                   # the newest 50
mock-email list --to ada@example.com    # sent to an address (any part of it)
mock-email show latest                  # the newest email: fields, links, text
mock-email show <id> --html             # its HTML body (--raw: as it arrived)
mock-email list --json                  # and show <id> --json: for scripts
mock-email delete <id|latest>...        # delete emails
mock-email reset                        # delete every email and setting (keeps the binary)
```

`show` lists the web links of the email, so a verification or password reset link is ready to
open.

## Let your coding agent read them

```bash
mock-email skill --init    # writes .claude/skills/mock-email and .agents/skills/mock-email
mock-email skill           # prints the same instructions
```

Inside a git repository the skill goes to the repository, otherwise to your home folder.
`mock-email update` rewrites it with the new version's skill; delete the `Generated by` line in it to
keep your own changes. It tells
the agent how to start mock-email, connect the app to it, and read a code or a link from the email
the app just sent. Then ask: `/mock-email sign up in the app and open the verification link`.

## Read the emails from a test

```bash
curl -s http://localhost:8025/api/emails                  # the newest first
curl -s 'http://localhost:8025/api/emails?to=ada@example.com'
curl -s http://localhost:8025/api/emails/latest           # fields, text, links, headers, attachments
curl -s http://localhost:8025/api/emails/latest/raw       # the message as it arrived
curl -s -X DELETE http://localhost:8025/api/emails/latest # delete one
curl -s -X DELETE http://localhost:8025/api/emails        # delete them all
```

## Build from source

```bash
cargo build-ui                  # build ui/ with imp into ui/dist, embedded into the binary
cargo install --path .          # install mock-email to ~/.cargo/bin
```

Each push to `main` builds the binaries and publishes a release for the version in `Cargo.toml`
(`.github/workflows/publish.yml`); `docs/` and `install.sh` are the GitHub Pages site
(`.github/workflows/pages.yml`).

See `AGENTS.md` for the development tasks.
