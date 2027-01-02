# Server Guide

This guide describes the KYCKR server: how you write routes, how the server
runs them, how you configure it and what it protects. The part of KYCKR that
reads and runs handlers is named the server in the code and in the settings.

`yckr --k <command>` and `kyckr <command>` are the same command. `yckr` is the
launcher from [YCKR](https://github.com/d31ma/YCKR).

## REST endpoints

A `server/controllers/<Name>Controller.*` file defines REST endpoints.
`RequestRoute` gives the base path. Method annotations select HTTP verbs and
optional paths. The method returns either a value that can
be serialized to JSON, or an explicit response descriptor:

```javascript
@RequestRoute('/products')
@Public
class ProductsController {
  @GetRoute
  async getProducts() {
    return { products: await loadProducts() }
  }
}
```

KYCKR turns ordinary values into JSON responses. To return HTML, the handler
must provide the body and explicitly select `text/html`:

```javascript
@RequestRoute('/products')
@Public
class ProductsController {
  @GetRoute
  getProducts() {
    return {
      status: 200,
      headers: { 'content-type': 'text/html; charset=utf-8' },
      body: '<main><h1>Products</h1></main>',
    }
  }
}
```

The server sends the HTML body unchanged. It performs no interpolation, component
expansion, control-tag evaluation, or server-side rendering. KYCKR rejects
`yon.html` with `YC1008`. This stops a project from gaining build-time handler
execution by accident.

A controller uses compile-time annotations, without a runtime annotation package:

- `GetRoute`, `PostRoute`, `PutRoute`, `PatchRoute` and `DeleteRoute`
  select the verb. Method names start with that verb, such as `getProducts`.
- `FromPath`, `FromQuery`, `FromBody`, `FromHeader` and `FromCookie`
  select argument values. Types validate arguments and model responses.
- Its providers are `@Service`, `@Store`, `@HTTPClient`, and `@Delegate`
  classes from the shared `server/<role>/` folders.
- `NeedsAll` infers the required dependencies. You write no
  constructor and no `Needs` list.

KYCKR checks role annotations before build or execution. A type and its file
must have the suffix that matches the role, and the file must be in the shared
role folder. Controllers live directly in `server/controllers/`. Old
`server/routes/`, `yon.*` entries and `OPTIONS.schema.json` are refused.
`OPTIONS` and `/api.json` publish schemas generated from the method types:
`OPTIONS` only to a caller that the route's access rule lets in, and
`/api.json` only for public routes. See
[server annotations](BACKEND_ANNOTATIONS.md) for the annotation names in each
language, scope semantics, and composition boundaries.

Every server language also supports optional
[behavior annotations](BEHAVIOR_ANNOTATIONS.md): `Setup`,
`NeedsAll`, `CacheSettings`, `Cached`, `PageDefaults`, `Entity`, `Table`
and outbound `HTTPClient` with `GetRequest` and the other request annotations.

- Adapters that the application selects own storage and transport.
- The names are global in every language, so no source file imports them
  (ADR 0046).
- Other languages use markers that the compiler recognizes, plus native
  execution adapters.
- You install no package.

The [annotation guide](BEHAVIOR_ANNOTATIONS.md) covers cache mutations,
explicit typed configuration, validation, and authorized Store queries
with derived method names.
[Project structure](BEHAVIOR_PROJECT_STRUCTURE.md) explains the shared role folders and the source-local annotation boundary.
The [Spring review](SPRING_ANNOTATION_REVIEW.md) separates the implemented
features from the deferred transaction and container capabilities.

`relay(command, request)` runs an explicit program without a shell. Its
stdout, stderr, and deadline are bounded, and KYCKR cleans up its process
tree. `.yckrrc.interpreters`, shebang handlers, and executable-handler
fallbacks are removed. `.yckrrc.workers` remains. Middleware and workers
can use any of the 15 server languages.

A `StreamRoute` method is a stream: it answers GET with server-sent events,
and the server sends each value it yields as one bounded event. Every server language
streams, each with its own form of generator: an async generator in
JavaScript and TypeScript, a `Stream` or `Iterator` in Java and Groovy,
`iter.Seq` in Go, `impl Iterator` in Rust, `coroutine.yield` in Lua and
`yckr::Generator` with `co_yield` in C++
([server annotations](BACKEND_ANNOTATIONS.md) lists them all). When a
subscriber drops or a deadline passes, KYCKR ends the whole handler process
group.
The properties `runtimes.javascript`, `runtimes.python` and `runtimes.ruby`
in `server/application.json` choose the runtime programs, by name or path.

## Server runtime

```sh
yckr --k serve
yckr --k serve --port 9000
yckr --k serve --production --port 9000
```

`kyckr serve` listens only on loopback. It takes a free port unless `--port`
names one. It answers only a caller that sends the backend secret: a frontend
on the same computer finds the address and the secret in a private file that
the server writes, or both sides read the secret from the file that
`--key-file` names. `--production` runs it as a production server.

The server first runs bounded capability probes for every runtime that the
project's handlers need. It runs them before it binds a socket, reports that
it is ready, registers routes or middleware, or starts workers.

- JavaScript and TypeScript share one JavaScript-runtime probe.
- Java and Kotlin share one Java-runtime probe.
- A missing executable is `KY2112`.
- A capability that is installed but unusable is still a bounded `KY2101`
  readiness failure.
- The C# probe resolves the installed SDK. It then builds a minimal project
  that the framework owns, with isolated temporary CLI and NuGet state. So an
  installation with only the runtime cannot report readiness.

`yckr --k doctor` reports the tools that a project needs.

The runtime supports:

- exact and dynamic filesystem routes;
- standard HTTP methods, bodies, headers, and route parameters;
- before and after middleware, through the same supervised protocol;
- scheduled workers declared in `.yckrrc`;
- bounded, append-only topic logs, exposed as server-sent events;
- defensive response headers.

Topic subscriptions have these limits:

- at most 128 clients in total;
- at most 32 clients per topic;
- at most 32 active topics;
- 256 replay records kept for each active topic;
- at most 64 KiB per record;
- at most 16 MiB per log.

An `EventSource` without a cursor starts at the oldest kept record. When the
browser reconnects, it sends `Last-Event-ID` and resumes at the next record.
An explicitly stale cursor ends the stream with a named `topic-error` event.
Its JSON payload includes `code`, `message`, `category`, `guidance`, and
`terminal: true`. Clients should parse that event and call `close()`. For
`TY_TOPIC_CURSOR_STALE`, they should recreate the `EventSource` without
`?position=` to recover at the replay floor (the oldest kept record). When
capacity is full, the server returns HTTP 503. Close the attempted
subscription and retry with bounded backoff.

When a handler or middleware invocation fails, the response has a bounded
public message and an `x-yckr-request-id` header. The server writes a
redacted, structured failure event with the same request ID. The event also
names the `route` and the `handler` file. The ID sorts by time. Operators can
use it to match a failure that the client sees, without exposing child stderr or internal diagnostics over HTTP. A `KY2112` event adds
only the logical `runtime_family` and `failure_kind: "not_found"`. It does not
include the executable path, the operating-system error, environment values,
source, request body, or child output.

A handler that runs past its deadline (`KY2110`) answers
`504 Gateway Timeout`. A handler that is cancelled because the server is
stopping (`KY2111`) answers `503 Service Unavailable` with `Retry-After: 1`.
Other failures answer `500`.

A handler may write any amount of standard error. Past 64 KiB in one call,
KYCKR keeps the first 48 KiB and the last 16 KiB and drops the middle; the
call still succeeds. The environment variable `TAC_HANDLER_STDERR=1` writes
that output to `kyckr`'s standard error, one `handler.stderr` event for each
call. It is off by default. Turn it on only where that output may be logged.

A handler writes operational logs on every answer with `YonLog`, in every server
language: `YonLog.info("payment provider slow", {"upstream_ms": 2310})`, with
the levels `debug`, `info`, `warn` and `error`. `kyckr` writes each one to its
standard error as `{"event":"handler.log","level","message","fields","truncated","request_id","route","handler"}`,
whether the call answers, fails or times out. A call keeps at most 100 log
lines; past that, one `handler.log_dropped` line counts what was left out.
`handlers.loglevel` in `server/application.json` sets the lowest level that is
written (default `info`). Do not log secrets. See ADR 0127.

A socket closes with code 1013 when the browser does not read a message
within 10 seconds, or when the socket handler does not take one within 10
seconds.

### Readiness and shutdown

For `serve`, standard error is a stream of compact JSON lifecycle events.
Parse it one line at a time. The `runtime.signal_handlers_ready` event only proves which operating-system
signal handlers were installed. Despite its name, it does **not** prove that
the application is ready. Before you send traffic, wait for the command's
readiness line on standard output. For a deployed service, also wait for a
successful health probe.

The first supported signal emits `runtime.shutdown_requested` and requests a
graceful shutdown.

Then the server drains:

- It stops accepting connections at once. It closes topic and handler streams and WebSockets (close code 1001).
- Requests that are already running get 10 seconds to finish. A worker run or
  a topic delivery already in progress also gets that time; no new ones start.
- Requests still running after that are cancelled, and answer `503` with
  `Retry-After: 1`.
- Workers and handler processes then get at most 3 more seconds.

Give the process at least the grace period plus 4 seconds before you force
it to stop, for example with Kubernetes' `terminationGracePeriodSeconds`.
A second signal during graceful shutdown emits `runtime.shutdown_forced` and exits
immediately with one of these codes:

- `130` for Unix `SIGINT` or Windows CTRL-C;
- `143` for Unix `SIGTERM`;
- `131` for Windows CTRL-BREAK.

This interface cannot observe Unix `SIGKILL`, Windows `TerminateProcess`,
out-of-memory termination, or host shutdown.
[CLI Signal Lifecycle](SIGNAL_LIFECYCLE.md) describes the complete
structured event and privacy contract.

## Configuration

The optional file `server/application.json` holds the settings that are not
secret. The whole file is the `yon` namespace, so it has no root key.

- `kyckr serve --profile <name>` also reads `server/application.<name>.json`
  over the base file. `--profile a,b` reads both; later ones win. `kyckr test`
  takes the same option, and without it reads `server/application.test.json`
  when that file exists.
- `kyckr test` uses the database of the settings it reads, and the rows that
  the test units write stay there. Set another `datasource.url` in
  `server/application.test.json`. Without it, `kyckr test` prints the warning
  `KY2243`, except for `sqlite::memory:`, which keeps no rows.
- `--port` takes precedence over the file.
- Secrets are `NAME=value` lines in the ignored `.env` file at the project
  root. A property reads one through a `${NAME}` placeholder. No name in
  `.env` or the environment changes a property by itself.
- Datasource and Redis settings configure adapters that the application owns.
  They do not open connections automatically.
- `yon.datasource.driver` is `postgresql`, `mysql`, `mariadb`, `sqlite`,
  `sqlserver` or `byckr`. The `byckr` driver takes an absolute folder and
  keeps documents there instead of in SQL tables
  ([Managed storage](MANAGED_STORAGE.md)). A `kyckr` built without
  `--features shipped` has only `sqlite` and `byckr`.
- Restart the server to apply changes to private configuration.

See [Application configuration](APPLICATION_CONFIGURATION.md) for the
complete precedence rules, language examples, and deployment boundaries.

These settings choose the runtime programs:

| Property | What it changes |
| --- | --- |
| `runtimes.javascript` | The JavaScript runtime, as a program name or a path. Default `node`, or `bun` when only Bun is on `PATH`. |
| `runtimes.python` | The Python runtime. Default `python3` (`python` on Windows). |
| `runtimes.ruby` | The Ruby runtime, 3.3 or newer. Default `ruby`. |

`kyckr handler invoke --javascript-runtime`, `--python-runtime` and
`--ruby-runtime` override them for one call.

`kyckr` reads one machine setting from `~/.yckr/config.json`
(`%USERPROFILE%\.yckr\config.json` on Windows): `handlers.compileSeconds`, how
long one handler compile may run. Default 60, at most 900. The file must also
hold `"format": 1`. Without it, `kyckr` stops with `YC1504`:

```json
{
  "format": 1,
  "handlers": { "compileSeconds": 240 }
}
```

## Security boundary

By default, KYCKR uses:

- loopback networking;
- no shell dispatch when the framework invokes its own tools;
- bounded external input.

[The threat model](THREAT_MODEL.md) documents the threats and the remaining
risks.

Handler child processes, warm or not, still have the developer
account's normal access to the file system. The process supervisor controls
the protocol and the lifecycle. It is not an operating-system sandbox for
hostile code. Deploy handlers inside the isolation boundary that your
environment requires.

The operating system confines the network access of handlers
([ADR 0113](adr/0113-the-operating-system-confines-handler-egress.md)). A
handler, every process it starts and every Gateway command can connect only to its server's outgoing request guard and
resource endpoint on loopback. The guard lets a request through only to a
host in `outgoing.hosts`. Raw sockets, UDP (DNS included), other loopback
ports and Unix sockets are refused. macOS uses Seatbelt (`sandbox-exec`), and
Linux uses Landlock (Linux 6.7 or newer) with a seccomp filter. Windows has
no layer that an unprivileged process can apply.

`outgoing.sockets` in `server/application.json` declares one local service by
name ([ADR 0171](adr/0171-a-handler-may-use-one-declared-local-socket.md)). It
does not change the confinement: a handler still cannot open a Unix socket,
also not the declared one. The server opens it, sends one line for the handler
and gives back one line ([`LOCAL_SERVICE.md`](LOCAL_SERVICE.md)).

When the server cannot apply the layer:

- `kyckr serve --production` does not start, and reports `KY2113` with the reason.
- `kyckr serve` without `--production` starts, and logs a
  `handler.egress_unenforced` warning.

Where the platform already limits egress, such as a serverless network
policy, a VPC egress rule or a container network policy, the server can run
with only the outgoing request guard. This needs two settings:

- the project sets `"egress": {"enforcement": "proxy"}` in
  `server/application.json`;
- the operator starts the server with `kyckr serve --egress-floor proxy`.

The floor is the weakest enforcement the operator allows. The default floor is
`os`, and `proxy` is weaker than `os`. A project whose `egress.enforcement` is
weaker than the floor does not start: `KY2113` names both values. With both
settings, `kyckr serve --production` runs the guard without the operating-system
layer, and logs `handler.egress_unenforced` once. On Windows, and on Linux
kernels older than 6.7, production needs both. A handler can no longer open a connection that is
not HTTP, such as its own database driver; managed storage goes through the
resource endpoint and keeps working.

### Handler isolation

The server is serverless-first, so by default it keeps a handler's process
warm: the process that answers one request stays running and answers later
requests for the same handler, one at a time. An always-on server that wants a
clean process for every request can choose process mode in
`server/application.json`:

```json
{ "handlers": { "isolation": { "mode": "process" } } }
```

| `handlers.isolation.mode` | What runs a request |
| --- | --- |
| `warm` (default) | A warm handler process that serves many requests, one at a time |
| `process` | A new process for every request, stopped after the response |
| `firecracker` | The operator's Firecracker control program, described below |

In warm mode, `handlers.isolation.warm.maxrequests` (default 1000) sets how
many requests a process serves before the server replaces it, and
`handlers.isolation.warm.idleseconds` (default 60) sets how long an unused
process waits before the server stops it. The server also replaces a warm
process after a crash, a timeout, a cancellation or a protocol error.
Module-level state can survive between the requests one warm process serves;
a handler must not depend on it. Sockets always keep their own process. See
[ADR 0111](adr/0111-yon-keeps-handler-processes-warm-by-default.md).

Production operators can send JavaScript and Python handler execution through
a qualified Firecracker control program:

```json
{
  "handlers": {
    "isolation": {
      "mode": "firecracker",
      "firecracker": {
        "driver": "/usr/local/libexec/kyckr-firecracker",
        "pool": "production",
        "vcpus": 1,
        "memorymib": 256,
        "egress": "deny"
      }
    }
  }
}
```

The operator can set the weakest mode it allows with
`kyckr serve --isolation-floor <warm|process|firecracker>` (default `warm`).
A project whose mode is weaker than the floor does not start (`KY2010`).
Isolation has no environment variable of its own. A variable fills an
isolation setting only where the file asks with a `${NAME}` placeholder.
Warm values with another mode, and Firecracker values outside Firecracker
mode, are refused with `KY2010`.
Firecracker mode uses the same framed Handler Protocol,
deadlines, cancellation, bounded diagnostics, and response validation. The
server starts the driver with the arguments `invoke --protocol handler-v2`,
then the pool, CPU, memory and egress values, and sets
`KYCKR_HANDLER_PROTOCOL` to `2`. Firecracker mode
currently rejects TypeScript with `KY2010` before it starts the driver. It
also rejects the prepared Java, PHP, Kotlin, C#, and Rust paths with
`KY2010`. The reason is that the driver contract has no boundary for
transferring their artifacts. On Windows, mode `firecracker` fails with
`KY2010` at startup, because Firecracker needs a Linux host with KVM and the
server cannot check the driver's file permissions there. The configured
control program and host must be qualified separately. Setting the property
alone does not prove hardware isolation. See
[ADR 0014](adr/0014-environment-selected-yon-isolation.md).
