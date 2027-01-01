# Laravel for Rust Application

This is a full-stack Laravel for Rust application with an Inertia + React + TypeScript + Tailwind frontend.

## Project Layout

- `src/app.rs` — Application configuration (`Application::configure()`), migrations, auth, routing, and middleware.
- `src/routes/` — Route definitions (`web.rs`).
- `src/http/handlers/` — Request handlers organized by resource.
- `src/http/middleware/` — Application middleware (including `HandleInertiaRequests`).
- `src/models/` — Database models and factories.
- `src/policies/` — Authorization policies, one file per model.
- `src/mail.rs` — Mailables; their templates live in `resources/views/mail/`.
- `src/config/` — Application configuration structs.
- `src/console/` — Scheduled tasks.
- `src/listeners/` — Application listeners.
- `database/migrations/` — Database migrations, written in Rust.
- `resources/js/pages/` — Inertia React page components.
- `resources/js/locales/` — Lingui message catalogs (`.po`), one directory per locale.
- `tests/` — Feature and direct component tests (`#[laravel::test]`), built as one binary: declare each new file as a `mod` in `tests/main.rs`, which is also where `support` lives, or it is never compiled. A test that needs a process of its own gets its own `[[test]]` in `Cargo.toml`. Keep tests out of `src/`: the library and the binary are built without a test harness, so a `#[cfg(test)]` module there never runs.

## Commands

- Run tests: `cargo test` (filter by name, e.g. `cargo test posts`)
- Measure Rust coverage: `cargo coverage` (an alias for `cargo llvm-cov` that leaves out migrations and seeders; `--open` for the HTML report, `--summary-only` for the table)
- Run app commands: `laravel <command>` (e.g. `laravel route:list`, `laravel list`, `laravel migrate`), or `cargo run -- <command>` if the `laravel` CLI is not installed
- Lint Rust: `cargo clippy --all-targets`
- Format Rust: `cargo fmt`
- Run frontend tests: `npm test` (filter by file, e.g. `npm test -- conditions`; `npm test -- --project logic` leaves out those that need a browser, which `npx playwright install chromium` installs)
- Typecheck frontend: `npm run types:check`
- Lint/format frontend: `npm run check` / `npm run check:fix`
- Extract/check frontend messages: `npm run i18n:extract` / `npm run i18n:check`
- Build frontend assets: `npm run build` (or `npm run build:ssr` for SSR)

## Version Control

This repository uses [Jujutsu](https://jj-vcs.github.io/jj/) (`jj`) with a Git backend. Always use `jj` instead of `git`, for reading history as well as for changing it. Never run `git` commands that modify the repository (`git add`, `git commit`, `git checkout`, `git stash`, `git rebase`, `git reset`, `git push`…): they bypass jj's operation log and can leave the two out of sync.

In an Amp orb (`AMP_ORB=1`), jj isn't installed: use `git` there, as Amp tracks and ships the changes with it, and leave out `bin/workspace`, which needs jj.

- Inspect: `jj status`, `jj diff`, `jj log`, `jj show <rev>`
- There is no staging area: the working copy is itself a commit (`@`) and is snapshotted automatically by every `jj` command.
- Describe the current change: `jj describe -m "message"`; finish it and start a new one: `jj commit -m "message"` or `jj new`
- Edit an earlier change: `jj edit <rev>`, or `jj squash` to fold the working copy into its parent
- Branches are bookmarks: `jj bookmark create <name> -r <rev>`, `jj bookmark move <name> --to <rev>`
- Sync with remotes: `jj git fetch`, `jj git push --bookmark <name>`
- Undo a mistake: `jj undo` (see `jj op log`)
- Pass `-m` (or `--no-edit`) so commands never open an interactive editor, and avoid interactive flags such as `-i`.

## Parallel Workspaces

When several agents change code at the same time, give each its own [jj workspace](https://docs.jj-vcs.dev/latest/working-copy/#workspaces) with `bin/workspace`. It creates the workspace in `../<directory>-workspaces/<name>`, after the directory of the main one, with a copy of `.env`, a test database name of its own and its npm packages.

- Use one for each agent that edits files alongside another. Work in the main workspace when you are alone, and for agents that only read. Don't use `git worktree`, nor an agent tool's own worktree isolation, which relies on it.
- Run four at most, or five when most of them work on the frontend: each compiles the whole application into its own `target/`. Split the work so that each agent has a different area, and avoid having two of them add migrations.
- The agent that coordinates the others does this, from the main workspace:
  1. Commit what the agents need to start from, then run `bin/workspace add <name>` for each. A workspace starts from the parent of `@`, without the uncommitted changes of the main one; pass a revision to start from another.
  2. Give each agent the absolute path of its workspace, and tell it to run every command and edit every file there.
  3. When they are done, bring their commits together with `jj rebase`, resolve the conflicts, run `npm run i18n:extract` once, then run all the checks on the result.
  4. Run `bin/workspace remove <name>` for each. It deletes the directory and the test databases, and keeps the commits, along with any change left uncommitted. Ignored files are lost. Only remove the workspaces you created.
- An agent in a workspace:
  - Filters the tests while it works (`cargo test -j4 <name> -- --test-threads=4`), and runs all of them with `cargo test -j4 -- --test-threads=4` before it finishes. It passes `-j4` to `cargo clippy` too: the workspaces share the processor and the connections of one Postgres server.
  - Commits with `jj commit -m "message"`, and only touches its own commits. If `jj` says that the working copy is stale, it runs `jj workspace update-stale`.
  - Leaves `npm run dev` and `laravel migrate` to the main workspace: the ports and Redis are shared, and the workspace's own database is only there to name the copies the tests create.

## Conventions

- Check the installed framework docs first. Never guess Laravel for Rust APIs from Laravel PHP or other Rust frameworks—use the `writing-laravel-rust-apps` skill to locate and read the exact Markdown docs for the installed `laravel-rust` version.
- Check sibling files before adding new code and match the application's existing patterns. Be disciplined about creating new folders—organize cleanly by domain, keep a model's factory in the same file as the model, put its policy in `src/policies/`, and group small sets of events or listeners together rather than splitting every type into its own file.
- Keep handlers lean and resource-oriented, using standard CRUD actions (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`). When an operation doesn't fit those verbs, create a focused sub-resource handler module rather than adding custom verb functions to an existing resource.
- Write expressive, direct, idiomatic Rust. Favor clear domain names, short cohesive functions, and shallow structure over layers of indirection (no speculative repositories or abstract wrappers). Use comments sparingly—only for a non-obvious *why*, never to narrate what the code does.
- Keep tests straightforward and focused on app behavior. Write HTTP feature tests (`app.get`, `app.post`, etc.) with subsystem fakes (`queue::fake`, `mail::fake`, etc.), and test jobs, listeners, and scheduled logic directly in their own test files. Verify changes with real tests rather than throwaway scripts, and do not test framework behavior itself.
- Keep frontend logic that is worth testing in plain `.ts` modules, out of the components, and test it with [Vitest](https://vitest.dev/) in a `*.test.ts` file next to the module, importing from `vite-plus/test`. Leave wording, static markup and what React Aria does untested.
- Test a component, in a `*.test.tsx` file next to it, for what only shows once it is put together: what it sends, where the errors of the server go, what a setting changes of the others. These tests run in a browser. Render with `renderInApp` and stand for the server with `fakeServer`, both from `resources/js/testing/app.tsx`, and find elements by their role and name. Keep the test of a page out of `resources/js/pages/`, next to the components it is made of: every `.tsx` file in there is built as a page and shipped.

## UI Components

Build every new UI component on top of [React Aria Components](https://react-aria.adobe.com/) (`react-aria-components`, "RAC") wherever it provides a matching primitive: buttons, links, form fields, checkboxes, selects, comboboxes, menus, dialogs, popovers, tooltips, tabs, tables, date pickers, and so on.

- Do not hand-roll interactive behavior (focus management, keyboard navigation, ARIA attributes, overlays, selection) on bare `<div>`/`<button>` elements, and do not add another headless or styled component library when RAC covers the need.
- Fall back to plain HTML only for static, non-interactive markup, or when RAC has no suitable primitive. Reach for the lower-level `react-aria` hooks before writing behavior from scratch.
- Wrap RAC primitives in application components under `resources/js/components/` and reuse those in pages, rather than importing RAC directly into every page.
- Put what goes in a box on a page, such as a form, in a `Card` (`components/Card.tsx`), and take the classes of muted text from `components/styles.ts`, rather than writing them again.
- Style with Tailwind, using RAC's render props and `data-*` state attributes (`data-hovered`, `data-pressed`, `data-focus-visible`, `data-selected`, `data-disabled`…) instead of CSS pseudo-classes.
- Never guess RAC APIs. Look them up with the `react-aria` MCP server when it is available, or read the Markdown docs directly: append `.md` to any docs page URL (e.g. `https://react-aria.adobe.com/Button.md`); `https://react-aria.adobe.com/llms.txt` lists every page.
- Give every page inside the app a trail of breadcrumbs, from `components/Breadcrumbs.tsx`, through `AppLayout`'s `breadcrumbs` prop. Reuse the shared trails (organisation, repository, team) and end with the current page. Mark crumbs that show user-entered names with `isName`, so long names are truncated and get a tooltip. When a trail needs a parent the page doesn't have, such as the organisation, have the handler send its `id` and `name`.

## Localization

`en-GB` is the source locale, on both sides, and the messages are translated into `fr`. Write the source ones in British English (`organisation`, not `organization`). Code, URLs and identifiers keep their own spelling.

### Frontend

Frontend strings are localized with [Lingui](https://lingui.dev).

- Never hardcode user-facing text in `resources/js/`. Wrap JSX text in `<Trans>` and plain strings (props, attributes) in `t` from `useLingui()`, both imported from `@lingui/react/macro`. Use `<Plural>` for anything that depends on a count, and `msg` from `@lingui/core/macro` for messages defined outside a component.
- Leave brand names, user data and values coming from the server (such as validation errors) unwrapped.
- Take the title of a page from its `title` prop, which the server sends, wherever the page shows it whole, as in its heading, rather than writing or translating it again. A heading or a last breadcrumb may have words of its own when they say something else, or less because the breadcrumbs or the layout already say the rest: "Labels" for "Labels of Grants", "Publish this repository?" for "Publish Grants". Never set one with Inertia's `<Head>`.
- Give short or ambiguous messages (labels, buttons) a `comment` for translators, using the object form `t({ comment, message })`. Use `context` only when the same text needs different translations, such as a heading and a button.
- After adding or changing a message, run `npm run i18n:extract`, translate it, and commit the updated catalogs of `resources/js/locales/`. CI fails on a stale catalog (`npm run i18n:check`).
- Catalogs are compiled by the Vite plugin when imported, so there is no compile step and no generated file to commit.

### Server

Server strings are localized with `laravel::lang`, from the JSON files of `lang/`. The `localize` middleware picks the one the browser prefers among those there are, and `localize_for_user` the one a user chose.

- Never hardcode what a user reads. Wrap it in `lang::get!`, or in `lang::choice!` when it depends on a count, and in `__` or `trans_choice` in a view. `invalid!`, `abort_with`, `Access::deny`, `errors.add` and `#[error]` don't translate what they are given. `field.reject`, `.message`, a `label` and the `subject` of a mailable do: give them the text itself.
- Render a page with `render_page` (`src/http/page.rs`), which takes its title: it is that of the document, and a prop of the page. Clippy refuses `inertia::render`. Have a title tell its page from the others on its own, as a browser tab shows nothing else.
- To tell what a request did, or refused to do, flash a `Notice` (`src/http/notice.rs`), which has its wording. It is written at once, in the current language: a request that changes the language, or signs a user in, sets that of the next page first.
- Write whole sentences with `:placeholders`, not pieces to put together. Leave logs, panics and configuration errors in English, unwrapped.
- Write numbers, dates and lists with `Language` (`src/language.rs`), never with `strftime` or a format of your own: it goes by the same data as `Intl` in the browser. What is stored, compared or counted takes `Language::source()`, so it doesn't change with who reads it.
- Have an email write its dates and sentences once it is built, as `Moment` does in `src/mail.rs`, rather than in its constructor: only then is it in the language of its recipient. Send it to the `User`, not to their address, for it to be in theirs.
- A template of `resources/pdf/` gets its wording from its data.
- `lang::get!` panics outside the application: a test that reads a message takes an `Application`.
- After adding or changing a text, run `npm run i18n:extract`, which updates `lang/` too, translate it, and commit both.

### French

Leave no message untranslated: `npm run i18n:check` fails on one, on both sides, and on a text of the server whose `:placeholders` differ. Fill in `resources/js/locales/fr/messages.po` and `lang/fr.json` once `npm run i18n:extract` has added the message to them.

- Say "vous", and keep the gender of the reader out of the sentence ("Cette session", not "Vous êtes connecté").
- Put a non-breaking space before `:`, `;`, `?`, `!` and `%`, and inside « », and write apostrophes as `’`. A straight one before a `{` would escape it.
- Keep to these words: repository, démarche; application, dossier; applicant, demandeur; reviewer, instructeur; review, instruction; owner of an application, titulaire; draft, brouillon; submitted, déposé; under review, en instruction; approved, accepté; rejected, refusé; dismissed, classé sans suite; path, adresse; label of an application, étiquette; label of a field, libellé; element, élément; repetition, bloc répétable; field set, groupe de champs; entry, entrée; read-only, lecture seule; passkey, clé d’accès; access token, jeton d’accès; two-factor authentication, authentification à deux facteurs; authenticator app, application d’authentification; recovery code, code de récupération; administrator, compte administrateur; administrator role, rôle d’administration; locked account, compte verrouillé.

### Adding a locale

A user reads the application, and is written to, in their `locale`, which they start with from their browser and change on their profile. A guest reads the language their browser prefers. A page is all in one language: the version Inertia compares tells it, so the page is loaded afresh when it is to be in another, and the browser loads the messages of one only.

Add it to `Locale` (`src/models/locale.rs`) and to `resources/js/i18n/locales.ts`, under the same code, with a hyphen before the region. Run `laravel lang:publish <locale>` for the messages of the framework, then `npm run i18n:extract` for those of the application, and translate them all.

## Skills

Load the relevant skill under `.agents/skills/` when working on these areas:

- `writing-laravel-rust-apps` — Locating version-matched framework docs, application structure, resource handlers, action functions, and Rust style.
- `database-and-models` — Models, typed queries, relationships, forward-only migrations, schema builder, and factories.
- `validation-and-input` — Typed request bodies (`Valid<T>`), query structs (`Query<T>`), authorization hooks, and custom rules.
- `auth-and-authorization` — Session/request authentication, two-factor authentication, personal access tokens, password confirmation, auth pages, `#[policy]` structs, and permission checks.
- `queues-and-workflows` — Queued jobs, durable workflows, events, listeners, and scheduled tasks.
- `testing-laravel-rust-apps` — Writing feature tests, database/factory/seeder setup, faking subsystems, and testing jobs and scheduled code directly.
- `inertia-frontend` — Building Inertia v3 + React + TypeScript pages, forms, shared props, and Vite Plus assets.
- `upgrading-laravel-rust` — Upgrading `laravel-rust` to the latest release and applying applicable changes from the bundled `docs/upgrade.md`.
