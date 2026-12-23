# ADR 0160: A Second Listener Serves a Named Controller Group

- Status: Accepted
- Date: 2026-12-21
- Works with: [ADR 0096](0096-forwarding-headers-are-untrusted-at-the-edge.md)
  (forwarding headers), [ADR 0153](0153-unsafe-methods-from-another-site-are-refused.md)
  (`Origin` check), [ADR 0156](0156-an-s3-style-api-lives-under-a-prefix-now-and-on-a-second-listener-later.md)
  (the prefix form)

## Context

Some clients of an S3-style API refuse an endpoint with a path. They need the
API at the root of its own port. The KYCKR server binds one listener, on
loopback, behind the page server. YCKR refuses any new member under
`server`.

## Decision

1. **Shape.** A top-level `listeners` member of `server/application.json`.
   Each named listener has `port` (1 to 65535), `controllers` (class names,
   at least one) and `hosts` (at least one host name). It may add `host` (an
   IP address to bind) and `origins` (written like `server.origins`). Any
   other member is refused with `KY2010`. KYCKR reads the member itself, so
   YCKR does not change.
2. **Fail closed.** A listener without `hosts` stops the start with
   `KY2010`. So no listener ever answers every host name.
3. **Own routes.** The routes of a listed controller answer only on its
   listener. All other routes answer only on the main listener. A route of
   one listener gets `404` on the other, in both directions. A controller in
   two lists, or a name that is no controller with routes, stops the start.
4. **Own hosts.** A listener answers a `Host` in its own `hosts` list, or a
   local name (`localhost`, a `.localhost` name, a loopback address). Any
   other `Host` gets `403` with `KY2239`. `server.hosts` does not apply to it.
5. **Shared guards.** A group listener runs the same `Dispatch` code as the
   main listener: the app's middleware before and after, the route access
   rules, `server.maxbody` and the body file limits. It runs the same
   `OriginCheck` as the main listener, with its own `origins` list.
   It removes every `x-yckr-` header, so the backend secret and the backend
   call protocol never reach it. It removes `Forwarded`, `X-Forwarded-*` and
   `X-Real-IP` unless the peer is in `server.proxies`, and then writes the
   client address by the rules of ADR 0096 (see the amendment below).
6. **Bind.** Loopback unless `host` is written. A port equal to the server's
   port, to `server.port`, or to another listener's port stops the start with
   `KY2010`, naming `listeners.<name>.port`. A busy port stops it with
   `YC1302`.
7. **Main listener only.** The status route, the operator routes and the
   jobs routes stay on the main listener.
8. **No CORS answers yet.** A group listener does not answer CORS preflights.
   S3 clients are not browsers. A later change can add them.

## Consequences

- A tree without `listeners` behaves exactly as before.
- `yckr --kw --k serve`, `start` and `test` all bind the group listeners,
  because they all start the server through the same bind path.
- `yckr --kw serve --backend` forwards to one backend URL. It does not need
  to know about group listeners: their clients reach them directly.
- A future header check in front of the main listener must also be added to
  `GroupDoor`, or moved to a layer that both routers share.
- The front door (host check, header removal) lives in KYCKR for now. Moving
  it into the shared YCKR crates, so the page server and KYCKR use one copy,
  is a later ticket.

## Amendment (2026-12-22): the listener writes the client address

The first version removed false forwarding headers but wrote none, so a
handler got no client address. From a peer in `server.proxies` it kept any
`X-Real-IP`, so such a peer could name any client. Now `ClientAddress` writes
the headers of ADR 0096 for every request on a second listener. The limit of
open topic streams per client reads the same `X-Real-IP`, so it counts real
clients on a second listener too.

The page server has its own copy of these rules. `ClientAddress` passes the
same test cases. Moving the rules into the shared YCKR crates, so both servers
run one copy, is part of the ticket named above.
