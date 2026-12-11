# AGENTS.md - Project Guidelines

## Project Overview

mock-email - a local SMTP server for testing the emails of an app, written in Rust and distributed
as a single binary. It keeps the messages it receives in `~/.mock-email/emails` (the newest 100, a fixed
limit) and shows them in a web page, and `mock-email list` / `show` print them for agents. It is a sibling of mock-sso and follows its layout.

- `src/` - the Rust server: SMTP, the JSON API, and the user interface, embedded into the binary
  from `ui/dist` by `build.rs`.
- `docs/index.html` - the landing page at adam.sobaniec.com/mock-email (GitHub Pages, with
  `install.sh`): one static file, in the colors of the UI themes.
- `.github/workflows/` - `publish.yml` builds the binaries and releases the version of
  `Cargo.toml` on each push to `main`; `pages.yml` deploys `docs/` and `install.sh`. Bump the
  version and add a `CHANGELOG.md` entry for a release
- `ui/` - the user interface, a single page app built with imp. Run `imp skill` inside `ui/` to
  learn imp before changing anything there.

## Build Commands

```bash
cargo mock-email [args] # Run mock-email from source (fast profile, no LTO)
cargo verify            # fmt --check, clippy -D warnings and all tests
cargo build-ui          # Build ui/ with imp into ui/dist (embedded by build.rs)
cargo dev               # Build the UI and start mock-email
```

- `cargo verify` is the pre-commit check
- `cargo dev` and `cargo mock-email` start a server that runs until it is stopped (don't run them
  in the foreground). To try it without touching your own emails, run it with `HOME` set to a
  temporary folder and other ports (`-s 2026 -p 8026`)
- Format code: `cargo fmt` (server) and `imp fmt` (inside `ui/`)
- Lint code: `cargo clippy` (server) and `imp lint` (inside `ui/`)
- Build the UI into the server: `cargo build-ui`. Run it after every UI change. `ui/dist` is not
  committed
- The imp version is pinned in `ui/imp.json`. Move it with `imp update [version]` inside `ui/`

## Architecture

`src/main.rs` parses the arguments (`src/args.rs`), binds both ports, and serves SMTP on a thread
and HTTP on the main thread. `mock-email reset` empties `~/.mock-email` but `bin/`, where `install.sh` puts the binary
(`src/settings.rs`).

- `src/commands.rs` - `list`, `show` and `delete`: read the folder directly, no server needed
- `src/update.rs` - `mock-email update` from the GitHub releases (then `skill --refresh` with the
  new binary) and a once-a-day check for a new version when the server starts (from mock-sso)
- `src/skill.rs` - `skill` prints `src/templates/SKILL.md` without its front matter; `skill
  --init` writes it to `.claude/skills/` and `.agents/skills/` of the git repository, else of `~`.
  Keep the skill in step with the commands, the API and how to connect an app

- `src/smtp.rs` - the SMTP server: one thread per connection, EHLO/HELO, AUTH PLAIN and LOGIN
  (any login), MAIL, RCPT, DATA, RSET, NOOP, QUIT; no TLS
- `src/mailbox.rs` - the folder of `<id>.eml` files: the id is the arrival time in milliseconds
  and a counter, so names sort by age; saving removes the oldest past `KEEP` (100)
- `src/message.rs` - reads a message with `mail-parser` for the API (with its web links), adds the envelope
  (`Return-Path`, `X-Envelope-To`) to an SMTP message, and writes a message from the JSON of
  `POST /api/emails`
- `src/http/` - a small HTTP/1.1 server on `std::net` (from mock-sso)
- `src/app.rs` - routing: `/api/info`, `/api/emails[/<id>[/raw|/html]]`, the UI as the fallback
- `src/endpoints/` - `emails.rs` (the API) and `ui_app.rs` (the embedded UI)
- `src/json.rs`, `src/time.rs`, `src/colors.rs` - small helpers

The UI polls `GET /api/emails` and keeps the ids of the opened emails in `localStorage` (the
read state, persisted imp state `mockemail.read`); the HTML body shows in a sandboxed iframe from
`/api/emails/<id>/html`, served with a policy that runs no script.

## Code Style Guidelines

- **Dependencies**: Keep them minimal: `mail-parser` (MIME, charsets, encoded words) and `ureq`
  (rustls, for `mock-email update` only). The HTTP server, JSON and SMTP are in the crate
- **Errors**: API errors answer `{ ok: false, message }`
- **Comments**: Avoid writing comments, try to write self documenting code; module doc comments
  are fine
- **UI**: imp standard components wherever one fits; each component in its own file with a
  `*.skill.md` sidecar; follow `imp fmt`

## Security Considerations

- mock-email is for testing: it accepts any login and never delivers mail anywhere
- It listens on `127.0.0.1` only
- Everything it keeps is in `~/.mock-email`
