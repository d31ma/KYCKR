# ADR 0162: Header Values That Are Not UTF-8 Are Refused

- Status: Accepted
- Date: 2026-12-21
- Works with: [ADR 0153](0153-unsafe-methods-from-another-site-are-refused.md)
  (checks at the server front)

## Context

Handlers in every language receive request header values as text. Before
this ADR, the server copied each header value with a check that failed for
any byte outside visible ASCII, and it skipped a value that failed. So a
request with `X-Caller-Name: Zo\xebx` (a Latin-1 byte) reached the handler
without that header. The handler could not tell it from a request that never
sent the header. An app that decides who the caller is from a header could
then treat the caller as someone else. Valid UTF-8 values such as `Zoë` were
skipped the same way.

## Decision

1. **Refuse.** A request with any header value that is not valid UTF-8 gets
   `400` with `KY2238` before any route, job route, topic stream or socket
   runs. The check runs first on the main listener and on every second
   listener of a controller group (ADR 0160). One rule for every handler
   language: most of them take header values as text, so raw bytes cannot
   be passed on safely.
2. **Pass UTF-8.** Every UTF-8 value reaches the handler, ASCII or not.
3. **No values in answers or logs.** The answer and the log name no header
   value.
4. **Duplicates.** One bad value among several values of the same header is
   refused the same way.
5. **Names.** The HTTP parser accepts only token names, so a name is always
   ASCII; KYCKR needs no check for names.

## Consequences

- A missing header in a handler always means the caller did not send it.
- A client that sends Latin-1 header values now gets `400`, not a request
  without the header.
- A page server or proxy in front of KYCKR must pass such a value unchanged
  (KYCKR then refuses it) or refuse it itself. It must never forward the
  request without the header.
