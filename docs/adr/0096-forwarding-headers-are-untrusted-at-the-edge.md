# ADR 0096: Forwarding Headers Are Untrusted at the Edge

- Status: Accepted
- Date: 2026-10-03
- Works with: [ADR 0094](0094-local-host-names-and-host-validation.md) (the
  Host check runs in the same edge layer), [ADR 0062](0062-yon-uses-native-http-types.md)
  (native request types)

## Context

A server handler runs in its own process. A server in front of it accepts the
TCP connection and passes the method, target, headers and body on. Two things
were wrong with the client address:

- No handler learned the address of the client. Go's `*http.Request` had an
  empty `RemoteAddr`, Java and Kotlin `HttpExchange.getRemoteAddress()`
  answered `127.0.0.1:0`, and PHP had no `REMOTE_ADDR`.
- `X-Forwarded-For`, `Forwarded` and `X-Real-IP` from the browser reached the
  handler unchanged. Any client could claim any address, and a back end for front
  end (BFF) that relays these headers to its own services passed the lie on.
  Rate limits, audit logs and address allow lists that read them could be
  fooled.

Spring treats these headers the same way: `ForwardedHeaderFilter` and
`server.forward-headers-strategy` use them only when the application says a
proxy in front of it sets them, and Tomcat's `RemoteIpValve` uses them only
from listed internal proxies.

## Decision

The server that accepts the client's connection is the first proxy, so it
owns the forwarding headers. For the main listener that is the page server.
For every second listener it is `kyckr`. An edge layer runs there before
routing, also on the development server and on WebSocket upgrades. It reads
the address of the TCP peer.

- When the peer is not a trusted proxy, that server removes `Forwarded`,
  `X-Forwarded-For`, `X-Forwarded-Host`, `X-Forwarded-Proto`,
  `X-Forwarded-Port`, `X-Forwarded-Prefix` and `X-Real-IP`. Then it sets
  `X-Forwarded-For` and `X-Real-IP` to the peer address, `Forwarded` to
  `for=<peer>;proto=http`, and `X-Forwarded-Proto` to `http`.
- When the peer is a trusted proxy, that server keeps the headers it received
  and appends its own hop: the peer address to `X-Forwarded-For` and
  `for=<peer>;proto=http` to `Forwarded`. `X-Real-IP` becomes the client: the
  nearest address in `X-Forwarded-For`, read from the right, that is not a
  trusted proxy. A hop that is not an IP address stops the walk at the last
  trusted proxy.
- `server.proxies` in `server/application.json` lists the trusted
  proxies as IP addresses or CIDR ranges. It is empty by default, so loopback
  is not trusted either: another local program cannot claim a client address.
  A host name is refused, because a name can be re-pointed.
- The main listener of `kyckr` does not write the client address and does not
  read `server.proxies`. It refuses a caller without the backend secret with
  `403` before any handler runs. It passes the forwarding headers of a caller
  with the secret to the handler unchanged. So a proxy that calls it directly
  must remove these headers from every client request and write `X-Real-IP`
  itself.

Handlers in every Yon language read the same headers, so `X-Real-IP` is the
client address everywhere. Native request types that have a peer field fill
it from `X-Real-IP`: Go `Request.RemoteAddr` (`<address>:0`), Java and
Kotlin `HttpExchange.getRemoteAddress()` (port `0`) and PHP
`$_SERVER['REMOTE_ADDR']`. The other native request types have no peer
field.

## Consequences

- A handler can relay `X-Forwarded-For`, `Forwarded` and `X-Real-IP` to its
  own services as they are.
- An app behind a reverse proxy lists that proxy in `server.proxies`
  to see the real client. Without it, every request seems to come from the
  proxy.
- The port of the client is not passed on; native peer fields report port
  `0`.
- The first server does not terminate TLS, so it reports `proto=http` for its own hop. A
  trusted proxy that terminates TLS keeps its own `X-Forwarded-Proto`. For the
  same reason Go's `Request.TLS` stays `nil` and there are no verified client
  certificate chains: mutual TLS ends at the proxy.
- Tests that build a handler request directly set these headers themselves.

## Amendment (2026-10-18): CORS reads only the Origin header

The CORS answers of
[ADR 0103](0103-native-apps-reach-yon-through-a-declared-origin.md) depend
only on the `Origin` header and the list in `server.origins`. They never
read `Forwarded`, `X-Forwarded-Host`, `X-Forwarded-Proto` or any other
forwarding header, so the forwarding rules of this ADR do not change them,
and a trusted proxy cannot change which origins Yon answers.

## Amendment (2026-12-22): a second listener, and names with an underscore

- A second listener ([ADR 0160](0160-a-second-listener-serves-a-named-controller-group.md))
  has no page server in front of it, so KYCKR is its first proxy. On the main
  listener the page server is the first proxy. KYCKR
  writes `X-Forwarded-For`, `X-Real-IP`, `Forwarded` and `X-Forwarded-Proto`
  there by the rules above, from the TCP peer and `server.proxies`. An
  `X-Real-IP` that a listed proxy sends is never used: the value always comes
  from the chain in `X-Forwarded-For`.
- For a chain of several addresses, KYCKR reads `X-Forwarded-For` from the
  right. It skips each listed proxy and takes the first other address. When
  every address is a listed proxy, it takes the leftmost one. A hop that is
  not an IP address, such as `unknown` or an address with a port, stops the
  walk at the last listed proxy.
- On a second listener every `X-Forwarded-*` name from a peer that is not a
  listed proxy is removed, not only the five names listed above.
- PHP writes `X-Real-IP` and `X_Real_IP` to the same
  `$_SERVER['HTTP_X_REAL_IP']`, so a client could replace the address with the
  second name. KYCKR removes the underscore form of every forwarding name on
  both of its listeners, also from a listed proxy.
