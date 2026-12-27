# Signing in from the CLI, from MCP clients and from web apps

How a command-line tool, an MCP client (Claude, or any other) and a web app with a server of its
own get a token to use Redpoll on a user's behalf. The user opens a page, signs in if needed,
approves, and the tool or app works from then on. Today a token has to be made by hand on the
profile page and pasted.

The design is built on the access grants and tokens that already exist
(`src/models/access_grant.rs`). An OAuth authorization becomes one more way to create a grant: the
same per-kind permission, the same reach (all, picked, repositories), the same guard, and the same
`granted()` check, which the policies have yet to call: `/api/user` is the only route a token
reaches today, and it checks nothing. Only the way the grant is made and how long its tokens last
are new.

## Summary

- Redpoll is its own **authorization server** and its own **resource server**, for two resources:
  the API (`https://{host}/api`) and the MCP server (`https://{host}/mcp`).
- The flow is OAuth 2.1 **authorization code with PKCE** (S256 only), with no client secrets.
  - **The CLI** receives the code on a loopback redirect (`http://127.0.0.1:{port}/callback`).
  - **MCP clients** receive it on whatever redirect their metadata declares.
  - **Web apps** receive it on an `https` redirect, and their server exchanges it with a secret.
  - **The device grant** comes later, for a CLI with no browser on the machine.
- **Clients** are identified in one of two ways:
  - **Client ID Metadata Documents** for public clients: the `client_id` is an HTTPS URL to a JSON
    document describing the client. The CLI is a first-party client whose document Redpoll serves
    itself. Dynamic client registration is not built: the MCP spec deprecated it on 2026-07-28.
  - **Registered apps** for web apps, which keep a secret: an organisation registers the app in
    Redpoll, and gets a `client_id` and client secrets.
- **The consent page** is the token form without the name and the lifetime: the user chooses, kind
  by kind, how much of what the client asked for it gets, and which organisations, teams,
  applications or repositories that reaches.
- **Tokens:**
  - an access token lasts 1 hour;
  - a refresh token rotates at each use, and a reused one revokes the grant;
  - the grant ends after 90 days, or after 30 days if it reaches all of a kind, as personal tokens
    already do;
  - a web app's refresh token doesn't rotate, as it is useless without the secret, and its grant
    lasts while it is used, up to a year.
- **Audience:** each grant is for one resource (RFC 8707). A token for the API is refused by the
  MCP server, and the reverse.
- **Discovery:**
  - Redpoll serves Protected Resource Metadata (RFC 9728) for each resource and Authorization Server
    Metadata (RFC 8414).
  - A 401 says where to find them (`WWW-Authenticate: Bearer resource_metadata="…"`).
  - The code comes back with `iss` (RFC 9207).

## Standards and what is taken from each

| Standard | Used for |
|---|---|
| OAuth 2.1 (draft 13) | Authorization code + PKCE, refresh token rotation, no implicit grant, no password grant |
| RFC 7636 PKCE | `code_challenge_method=S256` only |
| RFC 8252 Native apps | Loopback redirect on any port for the CLI |
| RFC 8414 AS Metadata | `/.well-known/oauth-authorization-server` |
| RFC 9728 Protected Resource Metadata | `/.well-known/oauth-protected-resource/{api,mcp}`, `resource_metadata` in 401s |
| RFC 8707 Resource Indicators | One audience per grant, checked by the guard |
| RFC 9207 Issuer Identification | `iss` in every authorization response |
| RFC 7009 Token Revocation | `redpoll logout`, and a client disconnecting |
| RFC 6750 Bearer | `Authorization: Bearer` only, `insufficient_scope` challenges |
| RFC 6749 §2.3.1 Client password | `client_secret_basic` and `client_secret_post`, for web apps only |
| Client ID Metadata Documents (draft 00) | How every client, the CLI included, is identified |
| RFC 8628 Device grant | Later: a CLI on a machine with no browser |
| MCP authorization, 2026-07-28 | Ties the above together for MCP clients |

Not built: RFC 7591 dynamic client registration (deprecated by MCP; web apps are registered by
hand, on an organisation's pages), `private_key_jwt` (see the open questions), OpenID Connect (no ID
tokens: clients only need to act as the user, not learn who they are; `GET /api/user` tells them),
JWT access tokens (opaque tokens are checked against the database anyway, so a revoked grant stops
working at once).

## The flow

```
CLI / MCP client                 Redpoll                              Browser
     │  request without a token     │                                    │
     ├─────────────────────────────►│ 401  WWW-Authenticate: Bearer      │
     │◄─────────────────────────────┤   resource_metadata="…/mcp", scope │
     │  GET protected resource      │                                    │
     │  metadata, then AS metadata  │                                    │
     ├─────────────────────────────►│                                    │
     │  PKCE verifier + challenge,  │                                    │
     │  state, recorded issuer      │                                    │
     │  open /oauth/authorize?…  ───┼───────────────────────────────────►│
     │                              │◄── sign in if needed ──────────────┤
     │                              │    fetch client metadata (cached)  │
     │                              │─── consent page ──────────────────►│
     │                              │◄── approve (POST, CSRF) ───────────┤
     │                              │    grant + code created            │
     │◄─────────────── redirect_uri?code&state&iss ──────────────────────┤
     │  check state and iss         │                                    │
     │  POST /oauth/token           │                                    │
     │  code + verifier + resource  │                                    │
     ├─────────────────────────────►│ access token (1 h) + refresh token │
     │◄─────────────────────────────┤                                    │
     │  requests with Bearer        │                                    │
     ├─────────────────────────────►│ guard: hash, expiry, audience      │
```

The CLI skips the first two steps: it knows its host, and fetches the AS metadata directly. A web
app does too, and its server exchanges the code with its secret: see "Web apps".

## Endpoints

| Method | Path | Route file | What |
|---|---|---|---|
| GET | `/.well-known/oauth-authorization-server` | web | AS metadata |
| GET | `/.well-known/oauth-protected-resource/api` | web | Resource metadata of the API |
| GET | `/.well-known/oauth-protected-resource/mcp` | web | Resource metadata of the MCP server |
| GET | `/oauth/clients/cli` | web | The CLI's client metadata document |
| GET | `/oauth/authorize` | web, signed in | Checks the request, shows the consent page |
| POST | `/oauth/authorize` | web, signed in | Approves or denies, redirects to the client |
| POST | `/api/oauth/token` | api, no guard | Code and refresh token exchanges |
| POST | `/api/oauth/revoke` | api, no guard | RFC 7009 revocation |
| POST | `/api/oauth/device` | api, no guard | Later: device authorization |
| GET/POST | `/device` | web, signed in | Later: where the user types the device code |
| CRUD | `/organizations/{id}/apps` | web, signed in | The organisation's registered apps: `index`, `create`, `store`, `show`, `edit`, `update`, `destroy` |
| POST, DELETE | `/organizations/{id}/apps/{app}/secrets` | web, signed in | Makes a client secret, deletes one |

The token and revocation endpoints go in `src/routes/api.rs`, outside the group behind
`Authenticate::via::<AccessTokens>()`. That file has no session and no CSRF check, which an OAuth
client has neither of. The metadata gives their full URLs, so the `/api` prefix doesn't matter.

### Authorization server metadata

```json
{
  "issuer": "https://{host}",
  "authorization_endpoint": "https://{host}/oauth/authorize",
  "token_endpoint": "https://{host}/api/oauth/token",
  "revocation_endpoint": "https://{host}/api/oauth/revoke",
  "response_types_supported": ["code"],
  "grant_types_supported": ["authorization_code", "refresh_token"],
  "code_challenge_methods_supported": ["S256"],
  "token_endpoint_auth_methods_supported": ["none", "client_secret_basic", "client_secret_post"],
  "revocation_endpoint_auth_methods_supported": ["none", "client_secret_basic", "client_secret_post"],
  "scopes_supported": ["organizations:read", "organizations:write", "teams:read", "teams:write",
                       "applications:read", "applications:write"],
  "client_id_metadata_document_supported": true,
  "authorization_response_iss_parameter_supported": true
}
```

The issuer has no path, so clients find it at the first URL they try.

### Protected resource metadata

```json
{
  "resource": "https://{host}/mcp",
  "resource_name": "Redpoll",
  "authorization_servers": ["https://{host}"],
  "scopes_supported": ["organizations:read", "teams:read", "applications:read"],
  "bearer_methods_supported": ["header"]
}
```

`scopes_supported` lists the read scopes only, which is the least a client needs to work. A client
asks for write when a call needs it (see "Step-up").

## Scopes, and how they map onto a grant

A scope says the most a client asks for, kind by kind. What the token reaches within that is chosen
by the user on the consent page, as on the token form.

| Scope | Grant |
|---|---|
| `organizations:read` / `:write` | `organization_permission` = read / write |
| `teams:read` / `:write` | `team_permission` = read / write |
| `applications:read` / `:write` | `application_permission` = read / write |

- Write includes read, as `Permission` already says. Asking for both of a kind is asking for write.
- **What the consent page offers:**
  - The page offers, for each kind, no access up to the permission asked for, never more.
  - A kind not asked for isn't shown.
  - Without a `scope` parameter, the CLI is offered every kind at write, and an MCP client every
    kind at read.
- **The token response:** its `scope` field says what the user gave, kind by kind, so a client
  knows when it was given less than it asked.
- **Picks don't show in scopes.** Which organisations, teams, applications or repositories a token
  reaches is the grant's business. A client can't see that, and doesn't need to.

## Clients

### Client ID Metadata Documents

A `client_id` that is an HTTPS URL with a path is looked up as a metadata document. The only other
kind of `client_id` accepted is that of a registered app (`dnc_…`, see "Web apps"), which is read
from the database.

Fetching it:
- only `https`, on the default port;
- the host resolves to a public address only: no loopback, private, link-local or unique-local
  address, checked after resolution (against DNS rebinding);
- no redirects (`Policy::none()` through `configure_transport`), 5 seconds at most, 5 KB at most;
- the document's `client_id` is the URL exactly, and it has `client_name` and `redirect_uris`.

It is cached in `oauth_clients` for as long as its `Cache-Control` says, kept between 5 minutes and
24 hours. A fetch that fails while a cached copy is still fresh uses the copy. A fetch that fails
with no copy, or a document that is invalid, is shown as an error page. Never redirect then: the
redirect URI isn't known to be the client's.

### Redirect URIs

- The `redirect_uri` of the request is one of the document's, compared exactly.
- **Loopback exception:** for `http://127.0.0.1`, `http://[::1]` and `http://localhost`, the port
  is ignored (RFC 8252 §7.3). A native client opens whatever port is free.
- With a single redirect URI in the document, the parameter may be left out.

### The CLI as a first-party client

- **Its document is served by Redpoll** at `GET /oauth/clients/cli`, with name "Redpoll CLI" and
  the redirect URI `http://127.0.0.1/callback`.
- **Its `client_id`** is `https://{host}/oauth/clients/cli`.
- **No fetch:** the server recognises its own URL and reads the document from code rather than
  fetching it.
- **The consent page says it is Redpoll's own.**

The CLI therefore goes through the same code as any MCP client, and nothing about it is special
apart from not being fetched.

### Who the user is told the client is

`client_name` is whatever the document says, so anyone can call their client "Claude". The consent
page therefore shows two things:
- the name, and the host its document is served from ("claude.ai");
- for a loopback redirect, a note that it returns to a program running on this computer;
- for a registered app, the organisation that registered it, which Redpoll knows rather than the
  app claiming it, and its homepage's host.

## Consent

`GET /oauth/authorize` checks the request in this order:

1. **Sign-in:** a user who isn't signed in goes to sign-in, and comes back to the same URL. It comes
   first, so that a guest never makes the server fetch a client's document.
2. **Steps that show an error page and never redirect:**
   - `client_id` is a valid document, or a registered app;
   - `redirect_uri` is one of its own.
3. **Steps that redirect with an error** (`invalid_request`, `invalid_scope`, `unsupported_response_type`),
   with `state` and `iss`:
   - `response_type=code`;
   - a `code_challenge` with `code_challenge_method=S256`;
   - a `resource` that is one of Redpoll's two;
   - scopes that are all known.
4. **The page itself**, `OAuth/Authorize`:
   - the client, as above;
   - the kinds asked for, each in the fieldset of the token form, its access capped at the scope;
   - "Authorize" and "Cancel". Authorizing goes through the shared confirmation step: the user
     confirms it is them with a passkey or their password, unless they did in the last 5 minutes
     (`profile::confirmation::require`, and `confirmsIdentity` on the form).

The fieldsets are taken out of `NewAccessTokenForm` into a component both forms use, with the same
logic (`tokenScopes.ts`) and the same server checks (`profile::tokens::check`, moved where both can
call it).

The checked request is kept in the session under a random key, which the form sends back. The page
therefore can't be posted with parameters it didn't show.

`POST /oauth/authorize`:
- **Cancel:** redirects to `redirect_uri?error=access_denied&state=…&iss=…`.
- **Approve, in one transaction:**
  1. lock the user, check room for one more grant;
  2. create the grant with `oauth_client_id`, `resource` and `expires_at`, and attach its picks;
  3. create the authorization code.

  Then queue an email ("Redpoll CLI was authorised to use your account"), and answer
  `inertia::location(redirect_uri?code=…&state=…&iss=…)`. An Inertia visit can't follow a redirect
  to another origin.
- The page is sent with `X-Frame-Options: DENY`, so it can't be framed to trick a click.
- It is sent with `Referrer-Policy: no-referrer`, so the code in the redirect isn't leaked onward.

A grant whose code is never exchanged has no tokens. It goes with the daily task that already
forgets grants left empty by expired tokens. That task has to leave the grants created in the last
hour, or it would delete one whose code is about to be exchanged: a code lasts 60 seconds.

## Tokens

| What | Prefix | Lasts | Stored |
|---|---|---|---|
| Personal access token | `dnp_` | 7–365 days (30 if it reaches all) | hash, `access_tokens` |
| OAuth access token | `dno_` | 1 hour | hash, `access_tokens` |
| OAuth refresh token | `dnr_` | until the grant ends | hash, `access_tokens` |
| Authorization code | none | 60 seconds, once | hash, `oauth_authorization_codes` |
| Client secret of a web app | `dns_` | until deleted | hash, `oauth_client_secrets` |

- **Prefixes:** the personal prefix changes from `dn_` to `dnp_`. Nothing is deployed, so no token
  holds the old one. Distinct prefixes let a leaked token be told apart at a glance, and let secret
  scanners tell them apart.
- **When the grant ends:** an OAuth grant has an `expires_at` set at consent, 90 days after it, or
  30 days if it reaches all of any kind. Refreshing doesn't move it. After that, the user signs in
  again.

### `POST /api/oauth/token`

The request is form-encoded, and the answer is JSON with `Cache-Control: no-store`. Errors are
RFC 6749 §5.2 errors: `invalid_grant`, `invalid_request`, `invalid_client`.

A registered app authenticates every request with its secret, and only it does: see "Web apps".

**`grant_type=authorization_code`**, with `code`, `code_verifier`, `client_id`, `redirect_uri` and
`resource`:
- The code must be known, unused and unexpired, issued to this `client_id` for this `redirect_uri`
  and this `resource`.
- `SHA256(code_verifier)` must equal the challenge.
- **A code used twice** deletes the grant, and every token it gave with it, as OAuth 2.1 asks.
- Answers `access_token`, `token_type: "Bearer"`, `expires_in: 3600`, `refresh_token` and `scope`.

**`grant_type=refresh_token`**, with `refresh_token` and `client_id`:
- The token must be live, belong to a grant of this client, and not have been used.
- It is marked used, and a new access and refresh pair is issued. A web app's refresh token isn't
  rotated: it gets a new access token only.
- **A refresh token used twice** deletes the grant. A stolen and replayed token then cuts off the
  thief and the client both, and the user signs in again.
- The last refresh token of a grant counts as its "last used" in the profile.

**Rate limit:** `Throttle::per_minute(30)` per IP for the clients without a secret. A registered app
that gave the right one has a higher limit of its own, per `client_id`: its server refreshes the
tokens of all its users from one address.

### `POST /api/oauth/revoke`

Takes a `token` (access or refresh) and a `client_id`, and deletes the grant the token belongs to
if it is the client's. It answers 200 whatever happened (RFC 7009 §2.2), apart from a registered
app that fails to authenticate, which gets `invalid_client`.

## The resource servers

The `AccessTokens` guard (`src/http/guards.rs`) learns about audiences. Each route group says which
resource it is: the API group `api`, the MCP endpoint `mcp`. On top of today's checks, the guard
refuses:
- a refresh token, wherever it is sent;
- an OAuth grant whose `resource` isn't this one.

Personal grants have no `resource`, and both resources accept them. Claude Code can be set up with
a personal token in a header, for a user who'd rather not use the browser flow.

A refused token gets 401, with a challenge that says where to find the metadata:

```
WWW-Authenticate: Bearer resource_metadata="https://{host}/.well-known/oauth-protected-resource/mcp",
                         error="invalid_token"
```

The challenge for a request with no token is the same, without the `error`.

### Step-up, and what `granted()` answers

`granted(resource, needed)` already tells whether the grant permits something. Policies tell why it
doesn't, which decides the answer:
- **Not the permission of the kind** (no access, or read when write is needed): 403 with
  `error="insufficient_scope", scope="teams:write"`. A client then signs in again for the union of
  what it had and the scope asked, and the consent page offers more.
- **The permission, but outside the picks:** the resource is treated as not there (404 for the API,
  left out of lists and tool results for MCP). The user deliberately narrowed the token, so asking
  for more on each call would undo that.

`permits()` becomes `verdict()`, returning `Verdict::Permitted`, `Verdict::NotPicked` or
`Verdict::NeedsScope(scope)`: `Granted` stays the resource that is asked about, and `check` what
validates the form of a token. `granted()` gives policies what they need to answer accordingly.

## Data model

```
oauth_clients
  id                     uuid
  client_id              text, unique: the URL of its metadata document, or dnc_… when registered
  kind                   first_party | document | registered
  name
  uri, logo_uri          nullable: uri is a registered app's homepage
  description            nullable: registered apps only
  organization_id        nullable, cascade: the organisation that registered the app
  redirect_uris          jsonb
  fetched_at, stale_at   nullable: documents only; when to fetch the document again
  created_at, updated_at

oauth_client_secrets
  id
  oauth_client_id        cascade
  secret_hash            unique
  created_by             nullable user, set null
  last_used_at           nullable
  created_at

access_grants
  + oauth_client_id      nullable, cascade: null for a personal token
  + resource             nullable: api | mcp; null for a personal token, which both accept
  + expires_at           nullable: when an OAuth grant ends, whatever its tokens say; a web app's
                         moves forward at each refresh

access_tokens
  + kind                 access | refresh
  + used_at              refresh only: when it was exchanged; presenting it again ends the grant

oauth_authorization_codes
  id
  access_grant_id        cascade
  code_hash              unique
  code_challenge
  redirect_uri           as the request gave it, port included
  expires_at
  used_at
```

- A personal grant keeps its name. An OAuth grant is named after its client, with the host
  ("Redpoll CLI", "Claude · claude.ai").
- The access-grant migration hasn't been deployed, so it is edited in place, as the repository
  picks were. The new tables get a migration of their own.

## Profile

`/profile/tokens` lists personal tokens and authorised applications apart:
- **Access tokens:** as now.
- **Authorised applications:** one line per grant. Each shows:
  - the client, with its host and a "Redpoll" mark for first-party clients;
  - what it reaches, in the same summary as tokens;
  - authorised on, last used, ends on;
  - "Revoke", which deletes the grant and so every token of it.

  A CLI signed in on two machines shows twice. Each line is its own login, and each can be revoked
  on its own. A web app shows once, as it has one grant per user.

The email sent at consent links to this page.

## The CLI

The CLI doesn't exist yet. This is what it does to sign in, whichever repository it lives in.

`redpoll login [--host https://…]`:
1. `GET {host}/.well-known/oauth-authorization-server`, and check that `issuer` is the host.
2. Listen on `127.0.0.1:0`, so the system picks a free port.
3. Make a PKCE verifier (32 random bytes, base64url), its S256 challenge, and a random `state`.
4. Open the browser to `/oauth/authorize` with:
   - `client_id={host}/oauth/clients/cli`;
   - `redirect_uri=http://127.0.0.1:{port}/callback`;
   - `resource={host}/api`;
   - `response_type=code`, the challenge, and `state`.

   Also print the URL, for a browser it couldn't open.
5. On the callback, check `state` and `iss` (the recorded issuer, compared exactly).
   - Answer the browser with a page saying it can be closed.
   - Exchange the code.
6. Keep the tokens in the OS keychain (`keyring`), keyed by host.

Every call sends the access token. A 401 with `invalid_token` refreshes once and retries. A failed
refresh asks the user to `redpoll login` again.

`redpoll logout` revokes the refresh token and removes both tokens from the keychain.

`redpoll login --with-token` reads a personal token from stdin, for CI.

## MCP

This needs the MCP server of the framework (laravel/rust-framework#1142), which doesn't handle
authorization. Once it lands:
- the endpoint is mounted at `/mcp`, behind `Authenticate::via::<AccessTokens>()` for the `mcp`
  resource;
- tools call the same policies as the handlers, so `granted()` applies to them unchanged;
- a client is added with its URL, for example
  `claude mcp add --transport http redpoll https://{host}/mcp`. The first call gets the 401 above,
  and the client does the rest: metadata, consent in the browser, tokens.

Until then, everything up to the token endpoint is built and tested with the CLI and the API.

## Web apps

A web app is a service with a server of its own that works with Redpoll for its users: a council's
grants portal that files applications, a dashboard that reports on them. A user connects their
Redpoll account to it once, and from then on its server calls the API, often with nobody there (a
nightly sync). It differs from the CLI and MCP clients in two ways:
- **It can keep a secret**, so it authenticates when it exchanges a code or a refresh token (a
  confidential client). A stolen code or refresh token is then of no use on its own.
- **It runs unattended**, so its grant can't end every quarter for the user to come back and
  approve it again.

A web app that runs all in the browser, with no server, can keep no secret. It is a public client
like an MCP client: a metadata document, an `https` redirect URI, rotating refresh tokens. Nothing
in this section applies to it.

### Registering an app

A web app is registered in Redpoll rather than described by a metadata document. A metadata
document can't share a secret (CIMD allows only `none` and `private_key_jwt`), and registering
gives each app an owner who answers for it.

- **An app belongs to an organisation**, and the organisation's members manage it
  (`OrganizationPolicy::update`). It therefore outlives the person who registered it.
- **Its pages** are a resource of the organisation, `organizations::apps`, with standard CRUD
  actions, and `organizations::apps::secrets` for the secrets. "Apps" sits in the organisation's
  navigation, with the organisation's trail of breadcrumbs.
- **What it has:**
  - a name, a homepage URL and an optional description, which the consent page shows;
  - up to 10 redirect URIs: `https`, compared exactly. `http://localhost`, on any port, is also
    accepted, for development, and the consent page says that it returns to this computer;
  - a `client_id` that Redpoll makes, `dnc_` and 20 random characters. It is no secret: it is sent
    in the authorization URL.
- **Deleting an app** deletes every grant made to it, and so every token. Its page says how many
  users that disconnects.

### Client secrets

- **Making one:** on the app's page, through the shared confirmation step. It is shown once, `dns_`
  and 40 random characters, and stored hashed, like a token. Each organisation member gets an
  email saying who made it.
- **At most two at a time,** so a new one can be deployed before the old one is deleted. Each shows
  who made it, when, and when it was last used.
- **No expiry:** a secret lasts until it is deleted. The page suggests deleting one that hasn't
  been used for 90 days.
- **A leak:** the `dns_` prefix lets secret scanners find one. Deleting it stops the app at its next
  refresh, at most an hour later, without ending the users' grants: once a new secret is
  deployed, the app works again.

### The flow

```
Browser                       Web app (its server)               Redpoll
   │ "Connect Redpoll"  ─────►│                                     │
   │◄── 302 /oauth/authorize?client_id=dnc_…&redirect_uri=https://app/callback
   │        &resource=…/api&scope=…&state=…&code_challenge=…        │
   ├───────────────────────────────────────────────────────────────►│ sign in, consent
   │◄──────────── 302 https://app/callback?code&state&iss ──────────┤
   ├─────────────────────────►│ check state and iss                 │
   │                          │ POST /api/oauth/token               │
   │                          │ Authorization: Basic id:secret      │
   │                          │ code + verifier + resource ────────►│
   │                          │◄── access token (1 h) + refresh ────┤
   │                          │ keeps them on its server, per user  │
   │                          │ later: refresh_token + Basic ──────►│
   │                          │◄── new access token ────────────────┤
```

**Authorizing** goes as for any client, with these differences:
- **PKCE is still required.** OAuth 2.1 asks it of every client: it also stops a code stolen from
  one user being injected into another's session at the app.
- **The resource is `api` only.** MCP is for agents acting with the user there, not for apps.
- **The consent page** names the organisation that registered the app, with its homepage's host.
- **One grant per user and app:** approving again replaces the user's previous grant to the app,
  and deletes its tokens. The page starts from what the previous grant reached, so reconnecting
  to give a little more doesn't mean picking everything again. The CLI keeps one grant per login
  instead, since each machine is its own.
- **Consent is asked every time,** even of a user who already connected the app. Redpoll is no
  identity provider: an app sends a user here to connect, not on each visit, so there is nothing
  to save by skipping it.

**At the token endpoint:**
- **The secret is required,** with `client_secret_basic` (preferred) or `client_secret_post`, for
  every grant type. Missing or wrong, the answer is 401 `invalid_client`, with
  `WWW-Authenticate: Basic` when Basic was used. A secret sent for a client that isn't registered
  is refused too.
- **Secrets are checked by hash**, against each of the app's live secrets. The one that matched
  records `last_used_at`.
- **Refresh tokens don't rotate.** OAuth 2.1 asks for rotation of public clients only. Here the
  refresh token is useless without the secret, and rotation with reuse detection would end a
  grant whenever two of the app's workers refresh at the same time. The refresh token lasts as
  long as the grant.
- **Revocation** takes the same authentication.

**How long a grant lasts:**
- **One that picks:** 90 days after its last refresh, and a year after the consent at most. Each
  refresh moves `expires_at` 90 days on, up to that year. An app in use keeps working, and one
  that stopped is disconnected on its own.
- **One that reaches all of any kind:** 30 days after the consent, as for every token that reaches
  all. Refreshing doesn't move it.
- **When a grant ends,** the app's refresh gets `invalid_grant`, and the app asks the user to
  connect again.

## Device grant (later)

For `redpoll login --device`, on a machine with no browser (over SSH):
- `POST /api/oauth/device` gives a `device_code`, a `user_code` (8 letters from an alphabet without
  look-alikes, as `WDJB-MJHT`), `verification_uri` (`/device`), `expires_in` (600) and
  `interval` (5).
- At `/device` the user types the code, then sees the same consent page.
- The CLI polls the token endpoint with
  `grant_type=urn:ietf:params:oauth:grant-type:device_code`, getting `authorization_pending` or
  `slow_down` until the user approves.

The page asks the user to enter only a code they started themselves: device codes are the usual
bait of phishing.

## Security checklist

- **PKCE:** S256 only, on every request. A request with no challenge is refused.
- **The redirect:** `state` is the client's to check. `iss` lets a client that talks to several
  servers tell which one answered.
- **Errors before the redirect is trusted:** an invalid `client_id` or `redirect_uri` is shown as
  an error page, never redirected to (no open redirect).
- **Codes:** single use, 60 seconds, bound to the client, redirect URI, resource and challenge.
- **Tokens:**
  - hashed at rest, refresh tokens rotated, reuse ending the grant;
  - checked against the database on every request, so revoking takes effect at once;
  - one audience per grant, checked by the guard;
  - never in a URL;
  - answers that hold them are `Cache-Control: no-store`.
- **Fetching client documents:** public addresses only, resolved before connecting, no redirects,
  size and time limits, cached.
- **The consent page:**
  - can't be framed;
  - names the host as well as the client's claimed name, and the organisation that registered a
    web app;
  - has the user confirm it is them, by passkey or password, unless they did in the last 5
    minutes;
  - sends an email after each consent.
- **Client secrets:**
  - hashed at rest, shown once, scannable by their prefix;
  - made only through the confirmation step, with an email to the organisation's members;
  - required at the token and revocation endpoints for a registered app, never accepted for
    another client.
- **Rate limits:** on the token endpoint, consent and document fetches, as on the token form. Failed
  client authentication counts per `client_id` and IP together, and never has a request refused whose
  secret is right: the `client_id` is public, and anybody could shut an app out with it otherwise.

## Phases

| Phase | What |
|---|---|
| 1 | Authorization server for the CLI: metadata, first-party client, consent, codes, token and refresh, revocation, audiences in the guard, 401 challenges, profile list, email, the daily task leaving recent grants |
| 2 | Third-party clients: fetching and caching client metadata documents, the consent page's client line, loopback warnings |
| 3 | Web apps: registering apps on an organisation, client secrets, client authentication at the token and revocation endpoints, one grant per user and app, renewal by use |
| 4 | MCP: the `/mcp` endpoint once the framework has it, its resource metadata, `insufficient_scope` step-up through `granted()` |
| 5 | Device grant for the CLI |

Each phase comes with feature tests: the full flow through `app.get`/`app.post`, the code and
refresh reuse cases, and every error of the authorize and token endpoints. Client documents are
fetched through the HTTP client's fake.

## Open questions

- **How long an OAuth grant lasts:** 90 days for a picked grant, 30 for one that reaches all, with
  no sliding renewal. That means a CLI login every quarter at most. Web apps renew by use instead,
  up to a year; see their own questions below.
- **Where the CLI lives:** a binary in this workspace (`src/bin/redpoll.rs`, sharing nothing with
  the server), or a repository of its own.
- **MCP clients without CIMD:** support for Client ID Metadata Documents is a SHOULD. A client we
  want that only does dynamic registration would need RFC 7591, deprecated, as a fallback.
- **One grant for both resources:** a client that wants the API and MCP would sign in twice. RFC
  8707 allows several `resource` parameters, but one audience per grant keeps the guard simple.
- **Who may use a registered app:** any Redpoll user, as on GitHub, or only the members of its
  organisation until Redpoll has reviewed it? A review would add a "verified" mark to the consent
  page, and a queue for someone to work through.
- **How long a web app's grant lasts:** renewed by use up to a year, but 30 days if it reaches all.
  A portal that reads every application of an organisation would then be reconnected every month.
  Should a web app be refused a reach of all, so that it picks instead?
- **`private_key_jwt`:** an app that would rather hold no shared secret could sign its requests
  with a key, published at a `jwks_uri`. That is more work for the app's developers, and for us.
  Worth adding once someone asks.
- **Secrets that expire:** a secret lasts until it is deleted. A lifetime (a year, with reminders)
  would make rotation a habit, at the cost of an app that stops on the day nobody renewed it.
