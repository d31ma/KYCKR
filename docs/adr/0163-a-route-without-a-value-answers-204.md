# ADR 0163: A Route Without a Value Answers 204

- Status: Accepted
- Date: 2026-12-22
- Amends: the C++ `void` answer, which no longer sends a Content-Type
- Requested by: an application with Go handlers

## Context

A C++ `void` route answered 204. A route that declares no value in the other
languages answered 200 with the JSON body `null`. A Go route that returns
only `error` did the same. So one API answered in two ways, depending on the
handler language.

The server also added `Content-Type: application/json` to every handler
answer that had none, also to a 204, which has no body.

## Decision

A route method that declares no value answers 204 with no body and no
Content-Type when it succeeds, in every handler language. "Declares no
value" means the written return type is `void`, `Void`, `Unit`, `unit`,
`None`, `()`, `nil`, `Task`, `ValueTask`, `Promise<void>` or, in Go,
`error`; or a JSDoc, YARD or Lua `@return` with one of these; or, for a
controller method in Go, Rust or Kotlin, no written result type.

The adapters keep their answers. The server turns a 200 answer with the body
`null` (or `{}`, the Kotlin form of `Unit`) into 204 for such a route, and
drops Content-Type from every 204 route answer. A returned error takes the
usual error path.

A declared value that is null at run time keeps 200 and the body `null`: a
nil pointer, or `null`, `None` or `nil` from a method declared `Object`,
`any` or similar.

## Consequences

- A client that read `null` from a no-value route now gets 204 and no body.
- The rule lives in one place (`NoValueAnswer` in the server), so a new
  language follows it once its no-value type name is in the list.
- The default Content-Type is added in the shared `ServerResponse`. The
  server removes it from a 204 afterwards; a later change there can stop
  adding it.

## Amendment of 2026-12-23: a written status is kept

`@ResponseStatus(202)` or `@ResponseStatus(200)` on a route that declares no
value was ignored without a message, and the route answered 204. Such a route
now answers with the written status, without a body and without a
Content-Type. A route without `@ResponseStatus` still answers 204.
