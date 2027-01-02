# Hanaper

[![CI](https://github.com/tchak/hanaper/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/tchak/hanaper/actions/workflows/ci.yml)
[![Licence: MIT OR Apache-2.0](https://img.shields.io/badge/licence-MIT%20OR%20Apache--2.0-blue.svg)](#licence)
[![Rust 1.99+](https://img.shields.io/badge/rust-1.99%2B-orange.svg)](https://www.rust-lang.org)
[![Laravel for Rust 0.7](https://img.shields.io/badge/laravel%20for%20rust-0.7-FF2D20.svg)](https://laravel.com/rust)
![Status: early stage](https://img.shields.io/badge/status-early%20stage-lightgrey.svg)

Hanaper is a place for organisations to take applications in and review them: for a grant, a job, a permit, or anything else that starts with a form.

It is at an early stage. Building and publishing forms, applying, and reviewing and deciding on applications work.

## How it works

- An **organisation** invites its members and groups them into **teams**.
- A **repository** holds one form and the applications made to it. It starts as a draft, is published to open it to applicants, and is closed when it no longer takes applications. The applications made to a draft are tests, which are deleted once it is published, or along with it.
- A repository can be **duplicated** in any state, into a draft that has as much of it as its manager picks: its form as it was last published, its teams, its settings and its labels, but never its applications.
- The **form** is built in an editor a page at a time, from sections, repeatable blocks, notices and fields (text, numbers, dates, yes/no, choices). Parts of it can be kept for the reviewers only.
- Each publication is a **revision**. Hanaper shows what a publication changes before it is confirmed, and keeps the history of the form.
- Applicants start from a link, `/start/{path}`, which anyone can open, and sign in to apply. It leads to the **statistics** of the repository, as public: how long decisions took over about a year, what they were, and how many applications wait for one. Decisions are only added to them 20 or more at a time, so that they don't tell how a particular application ended. A repository has a canonical path and can have alternative ones that redirect to it.
- An **application** is filled in as a draft, then submitted to one of the repository's teams.
- Its owners can **duplicate** an application in any state for as long as its repository is open. The new one is a draft, with a copy of their answers or empty, but never with what the reviewers answered. The other owners they keep are invited to it.
- **Reviewers** browse the applications of a repository in a table, with columns for what the form asks, and each keeps their own saved views of it. They start the review of an application, correct it, fill in the fields kept for them, and approve, reject or dismiss it.

Accounts sign in with a password or a passkey, and can hold several email addresses. Creating or joining an organisation or a team takes two-factor authentication.

The **administrators** of the platform see every account, lock those that shouldn't be used and unlock them, and give the role to others or take it back. They see nothing of what the organisations, the teams and the applications hold. What they do to an account is kept in its history.

Creating an organisation takes their word: a user asks for it, saying who they are, and an administrator accepts or refuses the request. Joining one takes an invitation and nothing else.

## Built with

- [Laravel for Rust](https://laravel.com/rust) on PostgreSQL
- [Inertia](https://inertiajs.com), React and TypeScript
- [React Aria Components](https://react-aria.adobe.com) and Tailwind CSS
- [Lingui](https://lingui.dev) for localisation, with British English as the source locale

## Getting started

You need Rust 1.99 or later, Node.js 22.18+, 24.11+ or 26+, and a PostgreSQL database.

```sh
cp .env.example .env          # then point DATABASE_URL at your database
cargo run -- key:generate
cargo run -- migrate
npm install
npm run dev
```

`npm run dev` starts the server, a queue worker, the scheduler and Vite, and restarts them when the code changes. The app is served at <http://localhost:8000>.

In development, emails are not sent: they are written to `storage/logs/laravel.<date>.log`, which is where to find the link that confirms a new account's address.

## In production

`.env.example` is for development. In production, set at least:

- `APP_ENV=production` and `APP_DEBUG=false`: an error shows its causes to anyone otherwise;
- `APP_URL`, with `https://`;
- `SHORT_ID_KEY`, a secret such as what `openssl rand -hex 32` prints: without it, the app doesn't start. It keeps the ids of repositories and applications from telling how many there are;
- `MAIL_MAILER` and `MAIL_FROM_ADDRESS`, as `log` only writes emails to the log;
- `TRUSTED_PROXIES`, when a proxy terminates TLS in front of the app;
- `INERTIA_SSR=false`, unless you build with `npm run build:ssr` and keep `node bootstrap/ssr/app.js` running.

On each deploy, run `./hanaper migrate --force`.

The first administrator is made from the command line, once they have signed up and confirmed their address: `./hanaper admin:add you@example.com`. They make the others from the application, and the command is there again should none be left.

Emails are sent by a queue worker. Keep `./hanaper queue:work` running under a process manager, and restart it on each deploy.

The app has scheduled tasks, such as deleting the sessions guests have left. They also delete:

- accounts that didn't confirm an email address within a week, once they have no application;
- email addresses added to an account that weren't confirmed within a week;
- draft applications nobody has changed for two months, whose owners are emailed a week before, or for a week when no owner has confirmed their primary address.

Have cron run them every minute:

```cron
* * * * * cd /path/to/hanaper && ./hanaper schedule:run >> /dev/null 2>&1
```

## Development

| Task | Command |
|---|---|
| Run the tests | `cargo test` |
| Measure the coverage of the Rust code | `cargo coverage --open`, after `cargo install cargo-llvm-cov` and `rustup component add llvm-tools` the first time |
| Run the frontend tests | `npm test`, after `npx playwright install chromium` the first time |
| Lint and format Rust | `cargo clippy --all-targets`, `cargo fmt` |
| Format the migrations, which `cargo fmt` doesn't reach | `rustfmt --edition 2024 database/migrations/*.rs` |
| Typecheck the frontend | `npm run types:check` |
| Lint and format the frontend | `npm run check`, `npm run check:fix` |
| Extract the messages to translate | `npm run i18n:extract` |
| List the app's commands | `cargo run -- list` |

The conventions the code follows are in [AGENTS.md](AGENTS.md).

## Licence

Hanaper is licensed under either of

- the Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- the MIT licence ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in Hanaper by you, as defined in the Apache-2.0 licence, shall be dual licensed as above, without any additional terms or conditions.
