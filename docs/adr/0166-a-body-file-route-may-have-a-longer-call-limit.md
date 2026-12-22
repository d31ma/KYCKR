# ADR 0166: A Body-File Route May Have a Longer Call Limit

- Status: Accepted
- Date: 2026-12-22
- Extends: `handlers.bodyfile.*` and `handlers.deadlineseconds`
- Requested by: an application that stores large files on slow drives

## Context

A route with `@FromBodyFile` gets the path of a file that already holds the
whole request body. Its handler then moves the file to its place. When that
place is on another drive, the move is a copy. `handlers.deadlineseconds`
allows at most 300 seconds for one handler call, so a large file cannot reach
a slow drive in one request.

These timers apply to such a request:

| Step | Timer | Changed here |
| --- | --- | --- |
| The server receives the body into the file | `handlers.bodyfile.idleseconds` and `handlers.bodyfile.slowestbytes`. No total limit. | no |
| The handler call: wait for a place, start the process, run the method | `handlers.deadlineseconds` | **yes** |
| The time that the server tells the handler process, its Gateways and its managed storage | the same deadline, less a short time for a clean stop | follows the call |
| One Gateway call inside the handler | at most `handlers.deadlineseconds` | no |
| The front door | KYCKR's listeners have no timer for an answer, and a paired KWYCKR has none either. A proxy in front of them may have one. | no |

The body is complete before the handler call starts. A slow sender holds one
upload place (`handlers.bodyfile.mostatonce`) and no handler process.

## Decision

`handlers.bodyfile.longcalls` in `server/application.json` lists the routes
that get another limit for their handler call:

```json
{ "handlers": { "bodyfile": {
  "folder": "/srv/uploads",
  "longcalls": [ { "method": "PUT", "path": "/files/{name}", "mostseconds": 7200 } ]
} } }
```

- `mostseconds` is a whole number from 1 to 86400 (one day). It replaces
  `handlers.deadlineseconds` for the handler call of that route only.
- One day is the longest limit that the Go, Rust and C++ adapters and `@Job`
  already accept. The largest body (5 TiB) fits in one day at about 64 MB per
  second. Work that needs longer belongs in a job.
- Each entry must name a route that takes `@FromBodyFile`, by the method and
  the path as the controller writes them. An unknown route, a route named
  twice, an unknown member or a wrong number stops the start with `KY2210`.
- Long calls have their own places, as many as normal calls have. So copies
  that run for hours never use the places of other routes. A long call also
  keeps its upload place until it ends.
- The access check and the size check run before the body is received, as for
  every body-file route.

## Why a property and not a key on the marker

- The time that a copy needs depends on the drives of one installation, not
  on the code. The operator can change a property without a new build.
- `@FromBodyFile` takes no arguments in any of the handler languages. A key
  would need a change in the shared parser for all of them.
- The person who writes the property is the person who owns the server. A
  second property that caps the first would protect the operator from their
  own file, so there is none. The fixed bound of one day is the cap.

## The names of settings

An application had set the body-file folder with an old environment name and
saw no effect. Settings are properties in `server/application.json`; the
environment and `.env` only fill `${NAME}` placeholders. `kyckr serve` and
`kyckr test` now print one line, `warning[KY2242]`, that names each old
`YON_HANDLERS_*` name they find and the property to use. They do not obey the
name, and they never print its value. A name that a `${NAME}` placeholder asks
for gives no warning.

## Consequences

- During a long copy the server sends nothing to the client. A proxy in front
  of the server needs a time limit for silent answers above `mostseconds`.
- A server that stops cancels a running long call, as it does any call.
- With `mostatonce` long calls running, further uploads get 503. Raise
  `handlers.bodyfile.mostatonce` when many slow copies are normal.
- The largest deadline in a handler frame is now one day instead of 300
  seconds. `handlers.deadlineseconds` keeps its own bound of 300.
