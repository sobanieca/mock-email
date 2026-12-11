---
name: mock-email
description: Test the emails of an app with mock-email, a local SMTP server that keeps the last 100 emails it receives and never delivers them. Use when asked to set up or check the emails an app sends in local development, to read a sign-up code, a verification or password reset link, an invitation or a notification, or to connect an app's SMTP or email API to a local mail catcher.
---

# mock-email

mock-email is a mail catcher for development. The app sends its emails to it over SMTP (or as JSON
over HTTP), and mock-email keeps them in `~/.mock-email/emails` (the newest 100; each new one
removes the oldest past that) instead of delivering them. The person reads them on a web page; you
read them with `mock-email list` and `mock-email show`.

## Start it

```bash
mock-email                 # SMTP on 127.0.0.1:1025, web page and API on http://localhost:8025
mock-email -s 2525 -p 9025 # other ports
```

`mock-email` runs until it is stopped: start it in the background, and wait until
`http://localhost:8025/api/info` answers. If a port is taken, it is probably already running: check
`/api/info` before you start another one. It listens on `127.0.0.1` only.

## Read the emails

These commands read the folder directly, so they work whether the server runs or not:

```bash
mock-email list                     # the newest 15: id, time, subject, from, to
mock-email list -n 50               # the newest 50 (there are 100 at most)
mock-email list --to ada@example.com    # sent to an address (any part of it, any case)
mock-email show latest              # the newest email: fields, links, text body
mock-email show <id>                # one email by its id from the list
mock-email show <id> --html         # its HTML body
mock-email show <id> --raw          # the message as it arrived (headers, MIME parts)
mock-email list --json              # { emails: [...], total }
mock-email show <id> --json         # every field, the text, the links, the headers, the attachments
mock-email delete <id|latest>...    # delete emails
mock-email reset                    # delete every email and setting in ~/.mock-email
```

`show` lists the web links of the email under `Links:` (the `href`s of the HTML body, else the URLs
in the text), so a verification or reset link is ready to open. The time is UTC. Before you trigger
an email, note the id of the newest one, so you can tell the new email apart: ids sort by arrival.

## Connect an app

SMTP: host `127.0.0.1`, port `1025`, no TLS, no STARTTLS, any user and password or none. Use
`127.0.0.1` rather than `localhost`, which may resolve to `::1` where nothing listens. An app in a
container cannot reach it on the host's `127.0.0.1`.

Change only the local development configuration of the app (a `.env`, a development settings file),
never the production one. Look for how the app configures email first, and use its own setting
names. Common ones:

| Stack                  | Local setting                                                                     |
| ---------------------- | --------------------------------------------------------------------------------- |
| Node.js (Nodemailer)   | `nodemailer.createTransport({ host: '127.0.0.1', port: 1025, secure: false })`    |
| A URL setting          | `SMTP_URL=smtp://127.0.0.1:1025`                                                  |
| Django                 | `EMAIL_HOST = '127.0.0.1'`, `EMAIL_PORT = 1025`, `EMAIL_USE_TLS = False`          |
| Rails                  | `config.action_mailer.delivery_method = :smtp` and `smtp_settings = { address: '127.0.0.1', port: 1025 }` |
| Laravel (`.env`)       | `MAIL_MAILER=smtp`, `MAIL_HOST=127.0.0.1`, `MAIL_PORT=1025`                        |
| Spring Boot            | `spring.mail.host=127.0.0.1`, `spring.mail.port=1025`                             |
| .NET (MailKit)         | `client.Connect("127.0.0.1", 1025, SecureSocketOptions.None)`                     |
| Python (`smtplib`)     | `smtplib.SMTP('127.0.0.1', 1025)`                                                 |
| Go (`net/smtp`)        | `smtp.SendMail("127.0.0.1:1025", nil, from, to, msg)`                             |

An app that sends through an HTTP email API (a Cloudflare Worker, a serverless function) posts the
email to mock-email instead, in local development only (`MOCK_EMAIL_URL=http://localhost:8025`):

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
`headers` is an object of extra header fields. That is the shape of the Cloudflare `send_email`
binding (`env.EMAIL.send(message)`), so a Worker can post the same object:

```js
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

A whole message can be posted as `message/rfc822` too. Answers `201 { ok, id }`.

## HTTP API

The same data, when the server runs (for a test that cannot run a command):

```bash
curl -s http://localhost:8025/api/emails                    # summaries, the newest first (?to=)
curl -s http://localhost:8025/api/emails/latest             # one email (or /<id>), with links
curl -s http://localhost:8025/api/emails/latest/raw         # the message as it arrived
curl -s http://localhost:8025/api/emails/latest/html        # its HTML body
curl -s -X DELETE http://localhost:8025/api/emails/<id>     # delete one (or latest)
curl -s -X DELETE http://localhost:8025/api/emails          # delete them all
```

## Rules

- mock-email never sends an email on: any address is safe to use.
- Keep mock-email to local development: never point a production or shared configuration at it.
- The person sees the emails at `http://localhost:8025`, with unread ones marked: send them there
  when they want to look at an email themselves.
