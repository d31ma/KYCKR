# ADR 0151: Unsafe Methods From Another Site Are Refused

- Status: Accepted
- Date: 2026-12-21
- Works with: [ADR 0096](0096-forwarding-headers-are-untrusted-at-the-edge.md)
  (forwarding headers), [ADR 0103](0103-native-apps-reach-yon-through-a-declared-origin.md)
  (`server.origins`)

## Context

A page on any site can send a form `POST` to a Yon route. The browser adds
the user's cookies. Before this ADR, Yon checked the `Origin` header only on
WebSocket upgrades. `server.origins` only shaped CORS answers, and CORS does
not stop a simple `POST`, `PUT`, `PATCH` or `DELETE` from running: it only
hides the answer. So any site could make a signed-in user change data
(cross-site request forgery, CSRF).

Every browser request reaches the KYCKR server through the page server. The
page server checks `Host`, rewrites the forwarding headers (ADR 0096),
answers CORS preflights, and forwards the browser's own headers with the
backend secret. So KYCKR sees the browser's `Host`, `Origin` and
`Sec-Fetch-Site`.

## Decision

1. **Which requests.** Only `POST`, `PUT`, `PATCH` and `DELETE` are checked.
   `GET`, `HEAD` and `OPTIONS` are never checked.
2. **Allowed:**
   - no `Origin` header (curl, other servers, webhooks, command line tools);
   - an `Origin` listed in `server.origins` (an allowed caller from another
     origin);
   - when the browser sends `Sec-Fetch-Site`: only the value `same-origin`.
     This covers `Origin: null` (a page with `Referrer-Policy: no-referrer`
     that posts a form) and a page served over `https` by a TLS proxy;
   - when the browser sends no `Sec-Fetch-Site` (older browsers): an
     `Origin` whose scheme, host and port equal the request's own. The host
     and port come from `Host`. The scheme is the first value of
     `X-Forwarded-Proto` as the page server leaves it (ADR 0096: kept only
     from a proxy in `server.proxies`), else `http`. A missing port is the
     scheme's default. Hosts are compared in lower case, with a trailing dot
     removed.
3. **Refused:** everything else, including `Origin: null` without
   `Sec-Fetch-Site: same-origin`, and an `Origin` header sent twice.
4. **Where.** A layer inside the backend secret check and before routing,
   the identity class, middleware, jobs and body reading. A refused upload
   costs nothing: its body is never read.
5. **Answer.** `403` with KYCKR's plain text error, code `KY2237`.
6. **Default.** On for every app, with no switch. Detecting "an app with a
   web page" is not needed: clients that are not browsers send no `Origin`
   and are not affected, so an API-only app loses nothing. A webhook
   receiver needs no exception for the same reason. There is no per-route
   opt-out and no global off switch: a browser caller from another origin
   is listed in `server.origins`, which already names the callers the app
   trusts.
7. **Sockets.** A WebSocket upgrade uses the same rule (it is a `GET`, but a
   socket can change data). It now also compares the scheme, accepts
   `Origin: null` only with `Sec-Fetch-Site: same-origin`, and refuses a
   doubled `Origin`.

## Consequences

- A cross-site form post to any Yon route gets `403` before any app code
  runs.
- An app behind a TLS proxy that is not in `server.proxies` still works in
  browsers that send `Sec-Fetch-Site` (all current ones). Older browsers
  then get `403`: list the proxy in `server.proxies`.
- A page on another origin (a sub-domain too) that posts to Yon must be in
  `server.origins`.
- In native development mode the page server adds the native app origin to
  its own CORS list only. KYCKR does not see it, so that origin must be in
  `server.origins` (`yckr --kw init` writes it).
