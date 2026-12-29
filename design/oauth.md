# Signing in from the CLI, from MCP clients and from web apps

How a command-line tool, an MCP client (Claude, or any other) and a web app with a server of its
own get a token to use Hanaper on a user's behalf. The user opens a page, signs in if needed,
approves, and the tool or app works from then on. Today a token has to be made by hand on the
profile page and pasted.

Hanaper doesn't build an OAuth server: Laravel for Rust is getting one. This says what the framework
does, what is left to Hanaper, and what is given up compared to a server of our own.

## Where the framework stands

As of 2026-12-27, none of it is released:

| Pull request | Adds | State |
|---|---|---|
| [#1502](https://github.com/laravel/rust-framework/pull/1502) | The OAuth server, behind the `oauth` feature | Open |
| [#1530](https://github.com/laravel/rust-framework/pull/1530) | `approving`: saving what the user chose on the approval page, in the transaction of the approval | Draft, on top of #1502 |
| [#1142](https://github.com/laravel/rust-framework/pull/1142) | MCP servers | Open, comes after #1502 |

Hanaper needs the first two before anything here is built: without `approving`, what the user picks
can't be saved along with the approval. Their names and signatures below may still change.

Personal access tokens are the framework's already, since 0.7.

## Summary

- **The framework** does the protocol: metadata, clients, codes, PKCE, tokens and their rotation,
  revocation, audiences, and the `401` that tells a client where to sign in.
- **Hanaper** does what a token reaches. The framework's scopes say what a client may do, and
  can't say with which organisations, teams, applications or repositories. An `AccessGrant` does,
  for an app as for a personal token, and policies ask `granted()`.
- **The consent page** is Hanaper's, with the fieldsets of the token form.
- **The first release** serves the CLI and any client that describes itself with a metadata
  document. MCP, web apps registered by an organisation and the device flow come after.

## What the framework does

| What | How |
|---|---|
| Authorization server metadata (RFC 8414) | `/.well-known/oauth-authorization-server` |
| Protected resource metadata (RFC 9728) | `/.well-known/oauth-protected-resource/{path}`, named in the `401` |
| Authorization code with PKCE | `GET /oauth/authorize`, `S256` only, `iss` in the answer (RFC 9207) |
| Tokens | `POST /oauth/token`. An access token lasts 1 hour and a refresh token 30 days, renewed each time it is used |
| Reuse of a code or a refresh token | Ends that login, and leaves the client's others alone |
| Revocation (RFC 7009) | `POST /oauth/revoke` |
| Audiences (RFC 8707) | One grant per user, client and resource. A token for `/api` is refused by `/mcp`, and the reverse |
| Client metadata documents | Fetched over HTTPS from public addresses only, without redirects, 5 KB at most, and cached |
| Client secrets | `client_secret_basic` and `client_secret_post`, stored hashed |
| Storage | `oauth_clients`, `oauth_grants` and `oauth_tokens`, which hold only hashes of secrets, codes and tokens |

`Authenticate` accepts its tokens and the personal ones on the same routes, and `RequireScopes`
checks the scopes of both.

## What Hanaper adds

### Setting it up

- The `oauth` feature, `laravel::oauth::tables!()` in a migration, and `app.oauth()` in `src/app.rs`
  with a description for each scope.
- `OAUTH_REGISTRATION=documents`: a client describes itself with a metadata document, or Hanaper
  creates it. Registering at `/oauth/register` stays off, as the MCP specification deprecated it.
- `oauth:prune`, daily, next to `auth:prune-tokens`.

### Scopes

| Scope | Permission of the grant |
|---|---|
| `organizations:read` / `:write` | `organization_permission` |
| `teams:read` / `:write` | `team_permission` |
| `applications:read` / `:write` | `application_permission` |

Personal tokens have these scopes already: `AccessGrant::scopes` makes them from the grant, where
writing includes reading. A client may ask for write alone, and that has to be read as both.

A scope is the most a client can do. **`RequireScopes` isn't enough for a route**, as it knows nothing
of the picks, nor of a user who gave less than was asked: policies have to ask `granted()`.

### The grant

`access_grants` gets a second kind of credential to narrow, next to `personal_access_token_id`:

```
access_grants
  + oauth_grant_id   string(26), nullable, unique, references oauth_grants, cascade
  + expires_at       nullable: when what the app was given ends, however much it is used
```

- A grant narrows one or the other: a check constraint refuses both.
- Disconnecting an app, revoking a client and pruning delete the row of `oauth_grants`, and so the
  `AccessGrant` and its picks.
- `oauth_grants.user_id` has no foreign key: deleting a user, which `retention` does, has to revoke
  their `Grant`s first.

### The request

`carry_access_grant` looks for the grant of a personal token. It learns to look for that of an OAuth
one, by the `grant_id` of the `AccessToken`, and goes on refusing a token that has none.

**It has to be on every route that takes a token.** It is on the `api` group today. A route without a
group, as those of MCP servers are, needs it as well: `granted()` takes a request with no grant for
one from a session, and permits everything.

### The consent page

`app.oauth().consent(..)` renders `OAuth/Authorize`:
- the client's name, `redirect_host` and the `warnings` of the framework, always: anyone can call
  their client "Claude", but not fake where the user goes next;
- the kinds asked for, each in the fieldset of the token form, its access capped at the scope. A
  kind that wasn't asked for isn't shown;
- "Authorise" and "Cancel", which post to `approve_url` and `deny_url`.

The fieldsets are taken out of `NewAccessTokenForm` into a component both forms use, with the same
logic (`tokenScopes.ts`) and the same server checks (`profile::tokens::check`, moved where both can
call it).

`approving` runs in the transaction of the approval, and an error undoes it. It:
1. requires the confirmation step, with a passkey or the password (`profile::confirmation::require`);
2. checks what was picked, and that no permission is above the scopes of the grant;
3. locks what is picked and the user, as `profile::tokens::store` does;
4. replaces the `AccessGrant` of this `oauth_grant_id`, if the user had approved the client before;
5. queues the email ("Hanaper CLI was authorised to use your account").

The page is skipped for some clients that Hanaper creates and the user approved before. `approving`
doesn't run then, and what they picked stays.

### How long it lasts

The framework ends a login that isn't used for 30 days, and never one that is. Hanaper keeps its own
limit, as for personal tokens: 30 days for a grant that reaches all of a kind, and a year for one that
picks. `approving` sets `expires_at`, `carry_access_grant` refuses the grant from then on, and a daily
task revokes the framework's `Grant`, so that the app asks the user again.

### The profile

`/profile/tokens` lists personal tokens and authorised apps apart. An app shows its name, what it
reaches in the same summary as tokens, when it was authorised, last used and when it ends, and a
button to disconnect it (`Grant::revoke`).

## Clients

### The CLI

Hanaper creates it, as a public client with a loopback redirect:

```sh
laravel oauth:client "Hanaper CLI" --redirect http://127.0.0.1/callback --public
```

The port of a loopback address is ignored, so the CLI listens on whichever is free. The page is shown
at each login, as another program can pose as the CLI.

`hanaper login [--host https://…]`:
1. reads `{host}/.well-known/oauth-authorization-server`, and checks that `issuer` is the host;
2. listens on `127.0.0.1:0`, and opens `/oauth/authorize` with a PKCE challenge and a `state`. It
   prints the URL too, for a browser it couldn't open;
3. checks `state` and `iss` on the callback, exchanges the code, and keeps the tokens in the
   keychain of the system, by host.

A `401` refreshes once and tries again. `hanaper logout` revokes the refresh token.
`hanaper login --with-token` reads a personal token, for CI. The client's id is generated, so each host
has its own: the CLI has to be told it, by a route of Hanaper's or a well-known id if the framework
lets one be chosen.

### MCP clients

They use a metadata document, and find everything else from the `401` of the server. Once #1142 is
released:
- the server is mounted at `/mcp` with `RequireScopes::any` of the read scopes and
  `carry_access_grant`. It has no `Authenticate`, which would answer first, without naming scopes;
- tools call the same policies as handlers;
- a client is added with its URL: `claude mcp add --transport http hanaper https://{host}/mcp`.

A personal token works there too, for a user who would rather paste one.

### Web apps

A service with a server of its own, such as a council's portal that files applications. An
organisation registers it on pages of its own (`organizations::apps`), over the framework's `Client`:
`Client::create`, `client.update()`, `client.rotate_secret()` and `client.revoke()`. Hanaper adds a
table that ties a client to its organisation, with the homepage and the description that the consent
page shows. Making a secret goes through the confirmation step, and the members are told by email.

## What `granted()` answers

`granted(resource, needed)` tells whether the grant permits something. Policies tell why it doesn't:
- **Not the permission of the kind:** `403`, with `insufficient_scope` and the scope that is needed, so
  that a client can ask for more. `RequireScopes` answers this by itself when it is the scope that is
  missing.
- **The permission, but outside the picks:** the resource isn't there (`404`, or left out of a list).
  The user narrowed the token on purpose, so it shouldn't ask for more on each call.

`permits()` becomes `verdict()`, which returns `Permitted`, `NotPicked` or `NeedsScope(scope)`. No
policy asks `granted()` yet, as `/api/user` is the only route there is: they have to before any other
takes a token, with or without OAuth.

## What is given up

| A server of our own had | With the framework |
|---|---|
| A choice for each login of the CLI | One grant per user, client and resource: picking again on one machine changes it on the others. Asked for on #1502, for later |
| A refresh token that doesn't rotate, for web apps | It rotates for all: an app has to refresh from one place at a time |
| Two secrets at a time for a web app | One: rotating it ends the old one at once |
| The `scope` of the answer says what the user gave | It says what the client asked for, even when the user gave less |
| Prefixes that tell each kind of secret (`hnp_`, `hno_`, `hnr_`, `hns_`) | `hnp_` for personal tokens. Those of OAuth have none, so secret scanners can't find them |
| The CLI described by a document that Hanaper serves | A client created on each host |

None is worth a server of our own. The `scope` of the answer and the prefixes are worth asking for
upstream.

## Phases

| Phase | Waits for | What |
|---|---|---|
| 0 | Nothing | Policies ask `granted()`, `verdict()`, the fieldsets and `check` shared |
| 1 | #1502 and #1530 | The feature, the consent page, `approving`, `oauth_grant_id`, how long a grant lasts, the profile, the email, the CLI's client |
| 2 | #1142 | The MCP server |
| 3 | Phase 1 | Web apps that organisations register |
| 4 | The framework | The device flow, for a CLI on a machine without a browser. Not in #1502 |

Each comes with feature tests, through `oauth::fake`, `oauth::authorize` and `oauth::token`.

## Open questions

- **Where the CLI lives:** a binary in this workspace, or a repository of its own.
- **Who may use a registered app:** any user, or only the members of its organisation until Hanaper
  has reviewed it?
- **How long a web app's grant lasts:** a portal that reads every application of an organisation
  reaches all, so it would be connected again every month. Should it have to pick instead?
