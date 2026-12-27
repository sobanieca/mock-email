# Changelog

## 0.1.4

- Dependency updates. `mock-email update` downloads with TLS by `aws-lc-rs`, which has post-quantum key
  exchange.

## 0.1.3

- A binary for Android on arm64, so mock-email runs in Termux. The install script and `mock-email update` pick
  it. The arm64 Linux binary did not start there (`Could not find a PHDR: broken executable?`).

## 0.1.2

- The web page is built with imp 0.1.20.

## 0.1.1

- The web page is built with imp 0.1.18: the delete buttons draw Lucide's renamed trash icon.

## 0.1.0

- An SMTP server on `127.0.0.1:1025` (any login, no TLS) and `POST /api/emails` for apps that
  cannot speak SMTP. The newest 100 emails stay in `~/.mock-email/emails`.
- A web page on `http://localhost:8025`: the list beside the open email, Raw, Delete and Delete
  all. Unopened emails are marked New; the browser keeps what was read, and Read all marks them all
  read.
- `mock-email list`, `show` and `delete` read the emails from the command line, with the web links
  of an email, without the server.
- `mock-email skill [--init]`: the instructions for AI agents, including how to connect an app.
- `mock-email update`, the install script and the release binaries for Linux and macOS.
