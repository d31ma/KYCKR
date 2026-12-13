# Tachyon

Tachyon is a full-stack framework. It supports many programming languages (it
is polyglot), and the file system defines its routes. Application developers
write standard HTML. Depending on the target, Tachyon then does this:

- It compiles Tac into web applications that render in the browser, and it
  dispatches Yon REST endpoints.
- It packages those views in native web-view hosts for macOS, iOS, Android,
  Linux, and Windows (tiers in [docs/SUPPORT_TIERS.md](docs/SUPPORT_TIERS.md)).

Target-native services give access to each platform's own SDKs.

`Tac` is the view and interaction layer. `Yon` is the server route and handler
layer. Users run both through the `yckr` launcher: `yckr --kw` runs Tac (the
`kwyckr` binary) and `yckr --k` runs Yon (the `kyckr` binary).

> [!IMPORTANT]
> This branch contains the Rust rewrite, written from scratch. Engineering
> phases 0 to 7 are implemented. 26.46.02 is the latest release; no target is
> promoted to supported yet. It is not a supported release and not a preview.
> [docs/CUTOVER.md](docs/CUTOVER.md) lists the gates, and
> [docs/SUPPORT_TIERS.md](docs/SUPPORT_TIERS.md) records each target's tier.

## Why Tachyon

- HTML is the only view language that application code uses.
- Files and directories define routes, components, handlers, and middleware.
- Tac templates support bounded expressions, conditionals, loops, components,
  and slots. The browser renders them. Tac has no server-side rendering (SSR)
  mode.
- Yon handlers return an HTTP status, headers, and a body. Tachyon does not
  render Yon templates. It does not run handlers during a build.
- A Tac service can be written in 14 languages: JavaScript, TypeScript, Dart,
  Rust, C#, F#, Go, Swift, Kotlin, Java, Ruby, Lua, Python and C++. In the
  browser, JavaScript and TypeScript run as they are. Ruby, Lua and Python
  run on a WebAssembly runtime (mruby, Lua 5.4 and Pyodide), and the others
  compile to WebAssembly (Dart, Kotlin and Java to WasmGC, C++ with
  Emscripten). Lua, Python and C++ work with limits. A native app can run Rust
  on every target, Swift on macOS and iOS, Kotlin on Android and C# on
  Windows natively instead. `yckr doctor` lists the tools each language needs.
  [Which languages can I use?](https://tachyon.del.ma/docs/service-languages)
  gives what each language can do.
- Content that is only data lives in `client/shared/data`. A view reads it as
  `data.<name>`.
- Yon runs 15 languages: JavaScript, TypeScript, Python, Java, Groovy, C#,
  F#, Kotlin, PHP, Rust, Dart, Go, Ruby, Lua and C++. `yckr --kw init` and `yckr --kw add`
  offer every one of them except C++. Routes are annotated controllers.
  Go annotations are comments such as `// @Service` (ADR 0050), Ruby
  annotations are comment lines such as `#[Service]` (ADR 0054), F#
  annotations are F# attributes such as `[<Service>]` (ADR 0073), Lua
  annotations are comment lines such as `-- @Service` above a class table
  (ADR 0085), and C++ annotations are attributes such as
  `class [[Service]] OrderService` (ADR 0099). Programs in other languages
  can still be called through an explicit `relay(command, request)` call.
- One project produces deterministic web and native artifacts. Deterministic
  means the same input always gives the same output.
- Tachyon sets explicit limits on generated output, child processes, input
  sizes, build hooks, and native fallback boundaries.
- Public manifests, schemas, diagnostics, and handler envelopes are versioned
  contracts. They live in YCKR's
  [api/](https://github.com/d31ma/YCKR/tree/develop/api).

## Quick start

### Install a release

KYCKR does not ship an installer. Users get `kyckr` through the `yckr`
launcher, which YCKR's `install.sh` (macOS and Linux) and `install.ps1`
(Windows) install. The launcher reads the `kyckr` version from the
`--k-version` flag or from the project's `yckr.lock`. When that version is
not in its cache, it downloads `kyckr` from the KYCKR release and checks its
SHA-256 before it runs it.

Each KYCKR release also has one `kyckr-<platform>` file for each system, for
example `kyckr-macos-arm64` or `kyckr-windows-x64.exe`, and a `SHA256SUMS`
file. To use a release file directly, download the file for your system and
check it against `SHA256SUMS` before you run it.

### Install a specific release, or roll back

To use one particular release, name its version in the project's
`yckr.lock` or with `--k-version`. To roll back, name the older version.

Rolling back the binary alone is not enough after a project was migrated. An
older release does not read the new layout: 26.36.01 ignores `server/controllers/`,
for example, and serves the page instead of the controller, without an
error. Restore the project's sources from before `yckr --kw migrate fix --write`
together with the older release. See
[Architecture and contribution](#architecture-and-contribution) for the
rest of a coordinated restore.

Before each release, the
[lifecycle drill](docs/RELEASE_ENGINEERING.md#lifecycle-drill) installs the
previous release, upgrades and migrates a sample app, and rolls back to the
previous release this way.

### Build from source

The rewrite also builds from source with stable Rust 1.97.1. This repo
builds the backend binary, `kyckr`:

```sh
cargo build --release --locked -p kyckr-cli --bin kyckr --features shipped
```

The frontend binary, `kwyckr`, is built from the KWYCKR repo. Then create an
app and preview it:

```sh
yckr --kw init hello --name "Hello"
cd hello
yckr --kw preview
```

`yckr --kw preview` is the development server. It builds the app, watches the
sources and dispatches Yon. Open the address it prints: a project with a
server listens on the port in `server/application.json`, which `yckr --kw init` sets
to `8080`, and a client-only project on `3000`. The generated project has an
HTML page at `client/pages/tac.html`. The compiler produces a render plan for
it. The external Tac runtime uses that plan to build the page's DOM in the
browser.

Build the release output, then serve it:

```sh
yckr --kw bundle
yckr --kw --k start
```

The build writes the web bundle to `dist/web/`. `yckr --kw --k start` serves that bundle
and dispatches Yon. It never builds, watches or restarts itself, so it is the
command for a deployed server. `yckr --kw preview --static` serves an existing bundle
without Yon on `127.0.0.1:3000`.

`yckr --kw preview` and `yckr --kw --k serve` start fast. When the output folder already
holds a build, they serve it at once and rebuild in the background; open pages
reload when the new build is ready. Each build prints how long every phase took.
The WebAssembly languages build in parallel: `TAC_BUILD_JOBS` sets how many
toolchains run at once (the default is a third of the CPU cores, from 1 to 4).
The development server builds C# services without the slow native relink;
`yckr --kw bundle` keeps the release settings. For a preview that runs for a long
time, use release builds: `kyckr` from
`cargo build --release --locked -p kyckr-cli --bin kyckr`, and `kwyckr` from
the KWYCKR repo.

A watching `yckr --kw preview` or `yckr --kw --k serve` notices when the `kwyckr` file on disk
changes, for example after `cargo build`. Open pages show "Tachyon was updated
on disk. Restarting the preview…", the server restarts itself with the new
`kwyckr` and the same arguments, and the pages reload. If the new `kwyckr` does not
start, the old server keeps running and the pages say why; it tries again when
`kwyckr` changes once more. `--no-self-restart` keeps the old `kwyckr` running.

## Project shape

```text
client/
  manifest.json
  pages/
    tac.html
  components/
    product-card/
      tac.html
      tac.css
  services/
    CatalogService.js
  remotes/
  stores/
  setups/
  entities/
  delegates/
  shared/
    assets/
    data/
    scripts/
    styles/
  models/
  tests/
server/
  application.json
  controllers/
    ProductsController.js
  services/
  stores/
  remotes/
  delegates/
  models/
  workers/
    cleanup.py
  tests/
middleware.js
.tachyonrc
```

Some files in this tree have a special role:

- `client/manifest.json` is the web app manifest and the whole Tac
  configuration (ADR 0052). Its `tac` member holds the public Tac settings
  and Tachyon's own settings: `origin`, `application`, `scripts`,
  `blockingScripts`, `styles`, `cache`, `metadata` and `sitemap`.
- `server/application.json` holds Yon's settings that are not secret. It has
  no root key. Secrets go in the ignored `.env` file.
- `.tachyonrc` holds only worker intervals.
- `middleware.<ext>` at the project root is the root middleware, in any Yon
  language.

A project needs only the files it uses. A client-only, server-only, or
full-stack project is valid.

## Tac views

A `client/pages/tac.html` file defines a page. Nested directories define URL
paths. A directory whose name begins with `_` defines a dynamic segment.

A page only combines components. Its `tac.html` contains component tags,
nested as needed, plus whitespace and comments. A page directory contains only
that file. Everything a page shows lives in a component under
`client/components/<name>/`. There, `tac.html` is the view and `tac.css` is
the optional style.

- Markup, a script, or a stylesheet beside a page fails with `KY1309`. The
  error names the component to move it into.
- Behaviour is a service in `client/services/`. A script beside a component
  view fails with `KY1310`. The error names the service file to move it into.
- A public method of a service or a controller only coordinates. A decision,
  a loop or `try` in it fails with `KY1314`; it moves into a private method
  that holds at most one of them (ADR 0063).
- A block of code that repeats (100 tokens over 10 lines, even with other
  names) fails with `KY1315`. It moves into a static method of a utility
  class in `client/shared/utils/` (Tac) or `server/utils/` (Yon) (ADR 0064).
- Dependencies point down: a loop of classes that need each other, a store
  that needs a service, or any class that needs a controller fails with
  `KY1327` (ADR 0069).
- Names are plain English: a clipped word such as `usr` or `cfg` fails with
  `KY1328`, and the help names the whole word.
- A method takes at most 4 parameters and a class needs at most 5 other
  classes (`KY1329`).
- A text or number written twice, or a number in a condition, needs a name:
  a class constant (`KY1330`).

For example, the page `client/pages/tac.html` combines two components:

```html
<site-shell>
  <catalog-grid />
</site-shell>
```

The component view `client/components/catalog/grid/tac.html` lists the
products:

```html
<main>
  <h1>Catalog</h1>
  <loop :for="product of catalog.products"><product-card :name="product.name" /></loop>
</main>
```

The service `client/services/CatalogService.js` holds the products:

```javascript
@Service
export default class CatalogService {
  products = [{ name: 'Anvil' }, { name: 'Bellows' }]
}
```

`client/manifest.json` declares site-wide scripts and stylesheets once, in
`tac.scripts` and `tac.styles`. The build links them into every document.
Each script in `tac.scripts` is a deferred module. A script that must run
before the first paint, such as one that applies a saved theme, goes in
`tac.blockingScripts`: the build links it as a classic script before the Tac
runtime. Files under `client/shared/` are published at stable
`/shared/...` URLs. Limits apply to the number of files and to their bytes.
Tachyon rejects symlinks and anything that is not a regular file.

### Expressions and control flow

Text can include (interpolate) bounded expressions in braces. Braces work
only in text: an attribute takes a value through a `:` name, and the build
refuses braces in a plain attribute with `KY1313`.

```html
<h1>{title}</h1>
<p :class="'status-' + state">{message}</p>
```

Structural control tags are compiler syntax. The compiler resolves them before
output. A browser or native renderer never receives them as unknown elements.

```html
<logic :if="products.length > 0">
  <ul>
    <loop :for="product of products">
      <li>{product.name}</li>
    </loop>
  </ul>
</logic>
<logic else>
  <p>No products yet.</p>
</logic>
```

`logic` and `loop` are the only conditional and iteration tags. The old
`<if>`, `<else>` and `<for>` elements were removed (KY1367); run
`yckr --kw migrate fix --write` to rewrite them. Counted loops also work: `<loop :for="let i = 0; i < 3; i++">{i}</loop>`. The compiler validates
comparisons, step direction, and iteration limits. See
[the client runtime migration guide](docs/CLIENT_RUNTIME_MIGRATION.md).

### Components, services, slots, and browser mounting

A directory under `client/components/` defines a Tac component. It has a
`tac.html` view and an optional `tac.css` style. The build resolves component
tags. A component tag can receive static props or bounded expression props.
Slots are scoped. Cycles fail before publication.

Behaviour is a service (ADR 0030; ADR means architecture decision record). A
service is one class in `client/services/<Name>Service.<ext>`:

- The class name is exactly the file name without its extension.
- The class has the `@Service` annotation and is the default export.
- The extension is one of `js`, `ts`, `dart`, `rs`, `cs`, `fs`, `go`,
  `swift`, `kt`, `java`, `rb`, `lua`, `py` or `hpp` (C++). Every one of them
  runs in the browser.
- `rs` (every native target), `swift` (macOS and iOS), `kt` (Android) and
  `cs` (Windows) also run natively in a native app. There they compile into
  the host instead of into WebAssembly. When a service has both, the platform
  language wins over Rust.

A `tac.js`, `tac.ts` or native `tac.*` file beside a component view fails
with `KY1310`. `yckr doctor` reports the toolchains you need.

A view refers to a service by its instance name. The instance name is the
class name without the `Service` suffix, with a lowercase first letter. For
example, `BasketService` is `basket`, and `UserListService` is `userList`. An
event handler or an assignment names either a bare handler or one
`service.member`.

The component view `client/components/basket/panel/tac.html` uses the
`basket` service:

```html
<input on:input="basket.query = $event.target.value" />
<button on:click="basket.add()">Add</button>
<output>Count: {basket.count}</output>
```

The service is in `client/services/BasketService.js`:

```javascript
@Service
export default class BasketService {
  count = 0
  query = ''

  @OnStart
  initialize() {}

  add() { this.count += 1 }
}
```

By default, a service is a page singleton:

- Tachyon constructs it when the first component that names it renders.
- Tachyon initialises it once, when that component activates.
- Every component that names it shares it.
- Tachyon disposes it when the user leaves the page.

`@Lifetime({"value":"prototype"})` gives each component instance its own service
instead. Tachyon constructs it with that instance's properties and disposes it
with that instance.

A service's collaborators live in `client/remotes/`, `client/stores/`,
`client/setups/`, `client/entities/` and `client/delegates/`.
A `@Needs` field named after a collaborator receives it, as it does for a
Yon service (ADR 0038). Yon uses exactly the same folders: `server/services/`,
`server/remotes/`, `server/stores/`, `server/setups/`,
`server/entities/`, `server/delegates/`. Every route shares them (ADR 0031).
The older `clients/` folder still works in both realms. New apps use `remotes/`
for outbound HTTP, socket and gateway classes. Annotations and class names do
not change. See [the migration guide](docs/REMOTES_MIGRATION.md).


Data types without a role live in `client/models/` or `server/models/`: in
TypeScript, Rust, C#, F#, Dart and Kotlin in both realms, Swift in the client,
and Java, Python and PHP in the server. A models file holds data, not
behavior. Other files import a model in their language's usual way, for
example `import type { X } from '/models/X.ts'`, `use crate::models::X;` or
`from models import X`. The framework adds the models files of a language to
every program it builds in that language, and never routes or ships a models
file on its own (ADR 0041, ADR 0043).

Tac is owned entirely by the client. Component mounting can be scheduled as
`load`, `idle`, `visible`, `interaction`, or `never`. A component that names a
service defaults to `load`. A mount policy on a component that names no
service fails with `KY1405`. The legacy `hydrate=` attribute is still accepted
as another name for mount scheduling. It does not enable SSR.

```html
<basket-panel mount="interaction"></basket-panel>
```

A service declares what it needs. It does not receive a runtime object:

- A `@Needs` field named `view`, `lifecycle`, `taskScheduler` or
  `resourceLoader` receives the owner's object of that kind.
  These are the names Spring uses.
- `@OnStart` runs once the owner's DOM exists.
- `@OnStop` runs on disposal.
- To publish an event, a class declares an uninitialised
  `applicationEventPublisher` field and calls `publishEvent(model)` with a
  value of a model type. The model's type name is the event name (ADR 0055).
- `@OnEvent` (or `@OnEvent({"condition":...})`) receives one payload of the
  model type of its parameter.
  `@Order(n)` sets the order of listeners. `@InBackground` can defer a listener.
- A field marked `@SessionState` persists per browser tab. A field marked
  `@LocalState` persists across sessions.
  Neither is secure storage.

There is no `this.tac` object and no implicit `mount()` hook. See
[application events and lifecycle](docs/APPLICATION_EVENTS.md) and
[the API and migration guide](docs/CLIENT_RUNTIME_MIGRATION.md) for cache
privacy rules, bounds, cleanup, and native asynchronous calls.

State belongs to a service, never to a page or a component view. Loop bindings
and the properties a parent passes stay unqualified. The compiler rejects a
`<script>` block in a page with `KY1309`, because a page has no owner to
receive it. Arbitrary inline JavaScript, script tags with attributes, and
executable state initializers fail with `KY1306`. The compiler never evaluates
them as authored source.

Nested loops use lexical scope. An inner loop can read every binding of its
parent loops. It can read them in its iterable, text, dynamic attributes,
conditions, component props, and event arguments. When a loop reuses a
binding name, the new binding hides the old one only in the nearest scope. A
following sibling sees the outer value again. Components receive evaluated
props and own those values. They do not inherit the caller's loop scope.

```html
<loop :for="account of accounts">
  <loop :for="role of rolesFor(account)">
    <account-role :label="format(account, role)" />
    <button on:click="select(account.id, role.id)">Select</button>
  </loop>
</loop>
```

## Yon REST endpoints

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

Tachyon turns ordinary values into JSON responses. To return HTML, the handler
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

Yon sends the HTML body unchanged. It performs no interpolation, component
expansion, control-tag evaluation, or server-side rendering. Tachyon rejects
`yon.html` with `KY1008`. This stops a project from gaining build-time handler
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

Tachyon checks role annotations before build or execution. A type and its file
must have the suffix that matches the role, and the file must be in the shared
role folder. Controllers live directly in `server/controllers/`. Old
`server/routes/`, `yon.*` entries and `OPTIONS.schema.json` are refused.
`OPTIONS` and `/api.json` publish schemas generated from the method types:
`OPTIONS` only to a caller that the route's access rule lets in, and
`/api.json` only for public routes. See
[Yon annotations](docs/YON_ANNOTATIONS.md) for the annotation names in each
language, scope semantics, and composition boundaries.

Every supported Tac and Yon source language also supports optional
[behavior annotations](docs/BEHAVIOR_ANNOTATIONS.md): `Setup`,
`NeedsAll`, `CacheSettings`, `Cached`, `PageDefaults`, `Entity`, `Table`
and outbound `HTTPClient` with `GetRequest` and the other request annotations.

- Adapters that the application selects own storage and transport.
- The names are global in every language, so no source file imports them
  (ADR 0046).
- Other languages use markers that the compiler recognizes, plus native
  execution adapters.
- You install no package.
- Tac stays client-only and never receives server credentials.
- Native page contexts have explicit cancellation and disposal. Synchronous
  runtimes check deadlines cooperatively.

The [annotation guide](docs/BEHAVIOR_ANNOTATIONS.md) covers cache mutations,
explicit typed configuration, validation, and authorized Store queries
with derived method names.
[Project structure](docs/BEHAVIOR_PROJECT_STRUCTURE.md) explains the shared role folders and the source-local annotation boundary.
The [Spring review](docs/SPRING_ANNOTATION_REVIEW.md) separates the implemented
features from the deferred transaction and container capabilities.

`relay(command, request)` runs an explicit program without a shell. Its
stdout, stderr, and deadline are bounded, and Tachyon cleans up its process
tree. `.tachyonrc.interpreters`, shebang handlers, and executable-handler
fallbacks are removed. `.tachyonrc.workers` remains. Middleware and workers
can use any of the 15 Yon languages.

A `StreamRoute` method is a stream: it answers GET with server-sent events,
and Yon sends each value it yields as one bounded event. Every Yon language
streams, each with its own form of generator: an async generator in
JavaScript and TypeScript, a `Stream` or `Iterator` in Java and Groovy,
`iter.Seq` in Go, `impl Iterator` in Rust, `coroutine.yield` in Lua and
`tachyon::Generator` with `co_yield` in C++
([Yon annotations](docs/YON_ANNOTATIONS.md) lists them all). When a
subscriber drops or a deadline passes, Tachyon ends the whole handler process
group.
The properties `runtimes.javascript`, `runtimes.python` and `runtimes.ruby`
in `server/application.json` choose the runtime programs, by name or path.

## Server runtime

`yckr --kw preview` and `yckr --kw --k serve` build the web output, dispatch Yon handlers, and
watch project sources by default. If a rebuild fails, the last good output
stays available. `yckr --kw --k start` serves an existing build and never rebuilds.

```sh
yckr --kw preview
yckr --kw --k serve --port 9000
yckr --kw --k serve --host 127.0.0.1 --no-watch
yckr --kw --k start --port 8080
```

The default bind address is loopback. A non-loopback address requires the
explicit `--allow-non-loopback` flag.

`yckr --kw --k serve`, `yckr --kw preview` and `yckr --kw --k start` first run bounded capability probes
for every runtime that the discovered Yon entry points need. They run them
before they prepare output, bind a socket, report readiness, register routes
or middleware, or start workers. This also applies to `--no-bundle`. A static-only project needs no
Yon runtime.

- JavaScript and TypeScript share one JavaScript-runtime probe.
- Java and Kotlin share one Java-runtime probe.
- A missing executable is `KY2112`.
- A capability that is installed but unusable is still a bounded `KY2101`
  readiness failure.
- The C# probe resolves the installed SDK. It then builds a minimal project
  that the framework owns, with isolated temporary CLI and NuGet state. So an
  installation with only the runtime cannot report readiness.

`yckr doctor` uses the same set of probes. It reports configured overrides by
environment-variable name, never by executable path.

The runtime supports:

- exact and dynamic filesystem routes;
- standard HTTP methods, bodies, headers, and route parameters;
- before and after middleware, through the same supervised protocol;
- scheduled workers declared in `.tachyonrc`;
- bounded, append-only topic logs, exposed as server-sent events;
- defensive response headers, and static serving that resists path traversal;
- hot updates of semantic CSS and services for development pages, with a safe
  reload fallback.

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
public message and an `x-tachyon-request-id` header. The server writes a
redacted, structured failure event with the same request ID. The event also
names the `route` and the `handler` file. The ID sorts by time. Operators can use it to match a failure that the client sees, without
exposing child stderr or internal diagnostics over HTTP. A `KY2112` event adds
only the logical `runtime_family` and `failure_kind: "not_found"`. It does not
include the executable path, the operating-system error, environment values,
source, request body, or child output.

A handler that runs past its deadline (`KY2110`) answers
`504 Gateway Timeout`. A handler that is cancelled because the server is
stopping (`KY2111`) answers `503 Service Unavailable` with `Retry-After: 1`.
Other failures answer `500`.

A handler may write any amount of standard error. Past 64 KiB in one call,
Tachyon keeps the first 48 KiB and the last 16 KiB and drops the middle; the
call still succeeds. `TAC_HANDLER_STDERR=1` writes that output to `kyckr`'s
standard error, and `TAC_ACCESS_LOG=1` writes one line per request (see
[Environment settings](#environment-settings)).

A handler writes operational logs on every answer with `YonLog`, in every Yon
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

OpenAPI generation and built-in telemetry from the legacy implementation are
deliberately out of scope.
[docs/PARITY_LEDGER.md](docs/PARITY_LEDGER.md) gives the exact compatibility
decision and migration action for each public feature.

## Building targets

```sh
yckr --kw bundle --target web
yckr --kw bundle --target macos
yckr --kw bundle --target ios
yckr --kw bundle --target android
yckr --kw bundle --target linux
yckr --kw bundle --target windows
yckr --kw bundle --target all
```

Non-web targets host the same compiled Tac HTML, CSS, and JavaScript in a
platform web view. There is no render-mode flag. There is no version of the
document built from native controls. Target-native services give operating
system (OS) access through a route-scoped `companion.invoke` bridge. Only the
packaged local application can use it.

| Target | Host | Output |
| --- | --- | --- |
| Web | bootstrap HTML, client render plans, CSS, modules, service worker | `dist/web/` |
| macOS | AppKit/WKWebView | `dist/macos/*.app` |
| iOS | UIKit/WKWebView | `dist/ios/*.app` |
| Android | Android WebView | `dist/android/*/*.apk` |
| Linux | GTK4/WebKitGTK | `dist/linux/` |
| Windows | Win32/WebView2 | `dist/windows/` |

Application authors still write semantic HTML and accessible custom elements:

```html
<design-button role="button" aria-label="Save">Save</design-button>
<design-app-bar role="banner" aria-label="Primary navigation">...</design-app-bar>
```

HTML and custom elements render through the platform's browser engine. Roles
are only accessibility semantics. They do not select adapters. The packaged
bundle owns navigation. Remote pages must never receive the application
bridge.

The native application identity lives in `client/manifest.json`
([ADR 0052](docs/adr/0052-the-manifest-is-the-tac-configuration.md)). The
standard members name the app (`name`, or `short_name`), choose the entry
route (`start_url`) and give the icons (`icons`). The `tac.application` member
holds what the standard lacks: the bundle `id`, the `version` and the
`window`:

```json
{
  "name": "Catalog",
  "start_url": "/",
  "tac": {
    "application": {
      "id": "com.example.catalog",
      "version": "1.0.0",
      "window": { "width": 1024, "height": 768 }
    }
  }
}
```

The manifest is sent to every browser, so these values are public. Never put
a secret in it. A `tachyon.json` or `tac.config.js` file stops the build with
a message that says where each value moved; `yckr --kw migrate fix --write` moves
the plain values for you.

A platform output is only as supported as its published evidence. A
successful cross-build is `buildable`. It is not `native-tested` or
`supported`. See [docs/SUPPORT_TIERS.md](docs/SUPPORT_TIERS.md).

## CLI reference

| Command | Purpose |
| --- | --- |
| `yckr --kw init [directory] --name <name>` | Create an app in a missing or empty directory. In a terminal it asks which parts, Tac and Yon languages, targets and examples you want; `--realm`, `--tac`, `--yon`, `--target` and `--features` give the same answers. It then checks the tools that the app needs and offers to install each one (`--yes`, `--skip-tools`) (ADR 0066) |
| `yckr --kw add language client\|server <language>`, `yckr --kw add target <target>`, `yckr --kw add feature <example>` | Add a language, a target or an example, with its tests and the same tool check |
| `yckr --kw preview [project]` | The development server: build, watch, dispatch Yon, and hot-update. It refuses to start while a public method has no test, unless `TAC_ALLOW_UNTESTED=1`. With a native `--target`, it opens the native app against this server |
| `yckr --kw preview [project] --static` | Serve an existing bundle without Yon |
| `yckr --kw --k serve [project]` (alias `yckr --kw dev`) | The older development-server command: build, serve, dispatch Yon, watch, and hot-update, on port 8080 by default |
| `yckr --kw --k start [project]` | Serve an existing bundle and dispatch Yon, without building, watching or restarting; for a deployed server |
| `yckr --kw bundle [project] --target <target>` | Build web or native artifacts. `--native` stages the native host without packaging it |
| `yckr --kw native-bundle [project] --target <target>` | Build a selected native host |
| `yckr --kw --k test [project]` | Run the project's `Test` units. `--coverage` fails when a public method of an annotated class has no test case |
| `yckr --kw types [project]` | Write TypeScript globals for the composed JavaScript and TypeScript classes into `.tachyon/types/` (ADR 0053) |
| `yckr --kw api freeze [project]` | Save the API baseline that later builds compare against, in `server/api-baseline.json` |
| `yckr --kw cache [status\|clean]` | Report where the runtime and build caches live, or remove them |
| `yckr doctor [project]` | Report the toolchains the project needs; `--install` offers to install each missing tool that Tachyon can install |
| `yckr --kw migrate check\|fix [project]` | Find what a project must change for this release; `fix` prints the automatic fixes and the manual steps, and `fix --write` applies the fixes (see [Migration](#migration-from-the-released-implementation)) |

`yckr --kw cache` manages the installation and runtime cache that `TAC_CACHE_DIR`
selects, including the shared copies of compiled Kotlin, Rust, Dart, Go and
Groovy handlers in `runtime/handlers-v1` (ADR 0037 amendment). It does
**not** inspect or clear a project's compiled handler cache at
`.tachyon/handlers`. For that cache, use the safe recovery procedure in
[the engineering standards](docs/ENGINEERING_STANDARDS.md#handler-cache-operations).

Useful options:

```text
-v, --version
--diagnostic-format human|json
--target <target>[,<target>...]
--out-dir <project-relative-directory>
--no-incremental
--no-bundle
--no-watch
--no-self-restart
--watch
--static
--native
--arch x64|arm64|universal
--release
--host <address>
--port <0..65535>
--allow-non-loopback
--coverage
```

`--hostname` is another name for `--host`.

`--target` accepts one target, a comma-separated list, or `all`. Aliases such
as `browser`, `darwin`, and `win32` are still accepted. Multi-target output
always goes exactly to `dist/web`, `dist/macos`, `dist/ios`, `dist/android`,
`dist/linux`, and `dist/windows`. `TAC_DIST_PATH` selects another output root.
Existing automation can also use `TAC_BUNDLE_TARGET`, `TAC_PREVIEW_TARGET`,
`TAC_TARGET`, `YON_HOST`, `YON_HOSTNAME`, `YON_PORT`, and `YON_SKIP_BUNDLE`.
Tachyon rejects `TAC_RENDER_MODE` and `--render-mode`. Native hosts run the
same Tac document in their platform web view and do not select a rendering
mode.

The public command names from the latest standalone binary are still
accepted. `yckr --kw help` lists `doctor`, `migrate` and `api freeze` with the
other commands. The internal qualification command `handler invoke` is left
out of normal help.

### Long-running command readiness and shutdown

For `serve`, `start`, `preview`, and `bundle --watch`, standard error is a
stream of compact JSON lifecycle events. Parse it one line at a time. The
`runtime.signal_handlers_ready` event only proves which operating-system
signal handlers were installed. Despite its name, it does **not** prove that
the application is ready. Before you send traffic, wait for the command's
readiness line on standard output. For a deployed service, also wait for a
successful health probe.

The first supported signal emits `runtime.shutdown_requested` and requests a
graceful shutdown.

`serve`, `start` and the development server of `preview` drain:

- They stop accepting connections at once. They close hot-update, topic and
  handler streams and WebSockets (close code 1001).
- Requests that are already running get 10 seconds to finish. A worker run or a topic delivery
  already in progress also gets that time; no new ones start.
- Requests still running after that are cancelled, and answer `503` with
  `Retry-After: 1`.
- Workers, the watcher and handler processes then get at most 3 more seconds.

Give the process at least the grace period plus 4 seconds before you force
it to stop, for example with Kubernetes' `terminationGracePeriodSeconds`.
`preview --static` may wait for connections to drain cooperatively, and
`bundle --watch` may finish its synchronous fingerprint pass or its current
bounded build. Supervisors should enforce their own grace period. A second
signal during graceful shutdown emits `runtime.shutdown_forced` and exits
immediately with one of these codes:

- `130` for Unix `SIGINT` or Windows CTRL-C;
- `143` for Unix `SIGTERM`;
- `131` for Windows CTRL-BREAK.

This interface cannot observe Unix `SIGKILL`, Windows `TerminateProcess`,
out-of-memory termination, or host shutdown.
[CLI Signal Lifecycle](docs/SIGNAL_LIFECYCLE.md) describes the complete
structured event and privacy contract.

## Configuration and hooks

The optional root `client/manifest.json` is the web app manifest. A browser
installs the app from it. Its `tac` member is Tac's public configuration. The
build links it from every page and publishes it at `/manifest.webmanifest`.

The optional root `server/application.json` belongs only to Yon. The whole
file is the `yon` namespace, so it has no root key.

- `kyckr serve --profile <name>` also reads `server/application.<name>.json`
  over the base file. `--profile a,b` reads both; later ones win. `kyckr test`
  takes the same option, and without it reads `server/application.test.json`
  when that file exists.
- CLI endpoint arguments take precedence over file values.
- Secrets are literal `YON_` assignments in the ignored `.env` file at the
  project root. Underscores map to nested paths.
- The private resolved Yon snapshot never enters client bundles. Builds never
  open `.env`.
- Datasource and Redis settings configure adapters that the application owns.
  They do not open connections automatically.
- `yon.datasource.driver` is `postgresql`, `mysql`, `mariadb`, `sqlite`,
  `sqlserver` or `fylo`. The FYLO driver takes `/absolute/root`. It
  serves repositories from a local document store instead of SQL
  ([ADR 0032](docs/adr/0032-fylo-datasource.md)). Release builds include
  every driver. A `kyckr` built from source has only `sqlite` and `fylo` unless
  it is built with `--features shipped` or `storage-all` (or one of `storage-postgres`,
  `storage-mysql`, `storage-sqlserver`; Redis is `storage-redis`).
- Restart the server to apply changes to private configuration.

See [Application configuration](docs/APPLICATION_CONFIGURATION.md) for the
complete precedence rules, language examples, and deployment boundaries.

### Environment settings

These variables change how `kwyckr` and `kyckr` build and run a project.

| Variable | What it changes |
| --- | --- |
| `TAC_BUILD_JOBS` | How many WebAssembly toolchains run at once. Default a third of the CPU cores, from 1 to 4. |
| `TAC_ACCESS_LOG` | `1` or `true` writes one `{"event":"http.access","method","path","status","duration_ms","request_id"}` JSON line to standard error per request. The path has no query string. Off by default. |
| `TAC_HANDLER_STDERR` | `1` or `true` writes each handler call's standard error to `kyckr`'s standard error as `{"event":"handler.stderr","request_id","route","handler","stderr","truncated"}`. It covers every kind of call, including streams, sockets and calls that fail, and leaves out `YonLog` lines, which are written as `handler.log`. The event holds the handler's own output, so turn it on only where that output may be logged. Off by default. |
| `TAC_ALLOW_UNTESTED` | `1` lets `yckr --kw preview` start while a public method has no test. |
| `TAC_CACHE_DIR` | The installation and runtime cache that `yckr --kw cache` manages. |
| `TAC_DIST_PATH` | The output root instead of `dist/`. |
| `TAC_CPP_WASM_COMPILER` | The `em++` that compiles C++ services to WebAssembly. Default `em++` on `PATH` (Emscripten 6.0.10 or newer). |
| `TAC_CPP_TEST_COMPILER` | The compiler for C++ test units. Default `clang++`. |
| `TAC_SWIFT_WASM_SDK` | The folder of the Swift SDK for WebAssembly, for Swift services on the web. |
| `TAC_SWIFT_WASM_COMPILER` | The `swiftc` for Swift services on the web. Default `swiftc`. |
| `TAC_KOTLIN_WASM_STDLIB` | The Kotlin/Wasm standard library (`kotlin-stdlib-wasm-js` `.klib`, the same version as `kotlinc`), for Kotlin services on the web. |
| `TAC_TEAVM_HOME` | The folder of the TeaVM 0.15.0 jars, for Java services. Without it, Tachyon can install TeaVM into its cache. |

These settings moved to `server/application.json`. The old variables
`TAC_HANDLER_LOG_LEVEL`, `YON_EGRESS_ENFORCEMENT`, `YON_JAVASCRIPT_RUNTIME`,
`YON_PYTHON_RUNTIME` and `YON_RUBY_RUNTIME` are no longer read, and they have
no alias:

| Property | What it changes |
| --- | --- |
| `handlers.loglevel` | The lowest `YonLog` level that `kyckr` writes as a `handler.log` line: `debug`, `info` (the default), `warn`, `error` or `off`. Any other value means `info`. |
| `egress.enforcement` | `os` (the default) or `proxy`. See [Security boundary](#security-boundary). Any other value fails with `KY2113`. |
| `runtimes.javascript` | The JavaScript runtime, as a program name or a path. Default `node`, or `bun` when only Bun is on `PATH`. |
| `runtimes.python` | The Python runtime. Default `python3` (`python` on Windows). |
| `runtimes.ruby` | The Ruby runtime, 3.3 or newer. Default `ruby`. |

`kyckr handler invoke --javascript-runtime`, `--python-runtime` and
`--ruby-runtime` override the runtime properties for one call.

`kyckr` reads one machine setting from `~/.yckr/config.json`
(`%USERPROFILE%\.yckr\config.json` on Windows): `handlers.compileSeconds`, how
long one Yon handler compile may run. Default 60, at most 900.

`yckr doctor` names the tools that a project still needs.

When the manifest sets `tac.origin`, the build writes `sitemap.xml` and
`robots.txt` itself. The sitemap lists every page route without a path
variable, except pages whose metadata sets `noindex`. A page route with a
path variable is listed once for each value that `tac.sitemap` names in a
data file under `client/shared/`:

```json
{
  "tac": {
    "origin": "https://example.com",
    "metadata": {
      "defaults": { "siteName": "Catalog", "image": "/shared/logo.png" },
      "routes": {
        "/": { "title": "Catalog", "canonical": "/" },
        "/products/_id": { "title": "Product", "noindex": true }
      }
    },
    "sitemap": {
      "/products/_id": { "data": "/shared/data/products.json", "values": "/products", "field": "id" }
    }
  }
}
```

`values` is a JSON pointer to a list in the data file. `field` names the
member of each listed object that fills the path variable; leave it out when
the list holds strings. A `canonical` or `image` that starts with `/` is
joined to `tac.origin`.

## Determinism and failure behavior

- Discovery and route ordering are canonical.
- Builds publish through a staging directory and an atomic swap.
- Incremental state is not trusted. Tachyon reuses it only after it verifies
  its digest.
- A failed build keeps the previous complete output.
- Repeated clean builds are byte-identical for identical inputs and
  toolchains.
- Artifact Manifest v1 records the target, inputs, outputs, toolchains,
  contracts, and digests.
- Diagnostics use stable `KY####` codes and can be emitted as JSON.
- During target builds, each real platform toolchain compiles the generated
  native source. Tests of the source shape do not replace that compilation.

## Security boundary

By default, Tachyon uses:

- loopback networking;
- escaped interpolation;
- no shell dispatch when the framework invokes its own tools;
- strict local asset schemes;
- bounded external input.

The native bridge is reserved for the packaged local document. Remote content
and subframes never get it. Native service code runs with the OS privileges of
the host process. It is not a sandbox, and it is not a fixed allowlist of
device APIs. [docs/THREAT_MODEL.md](docs/THREAT_MODEL.md) documents the
threats and the remaining risks.

Handler child processes, warm or not, still have the developer
account's normal access to the file system. The process supervisor controls
the protocol and the lifecycle. It is not an operating-system sandbox for
hostile code. Deploy handlers inside the isolation boundary that your
environment requires.

The operating system confines the network access of handlers
([ADR 0113](docs/adr/0113-the-operating-system-confines-handler-egress.md)). A handler, every process it starts and every
Gateway command can connect only to its server's outgoing request guard and
resource endpoint on loopback. The guard lets a request through only to a
host in `outgoing.hosts`. Raw sockets, UDP (DNS included), other loopback
ports and Unix sockets are refused. macOS uses Seatbelt (`sandbox-exec`), and
Linux uses Landlock (Linux 6.7 or newer) with a seccomp filter. Windows has
no layer that an unprivileged process can apply.

When the server cannot apply the layer:

- `yckr --kw --k start` does not start, and reports `KY2113` with the reason.
- `yckr --kw --k serve` and `yckr --kw preview` start, and log a `handler.egress_unenforced`
  warning.

Where the platform already limits egress, such as a serverless network
policy, a VPC egress rule or a container network policy, the server can run
with only the outgoing request guard. This needs two settings:

- the project sets `"egress": {"enforcement": "proxy"}` in
  `server/application.json`;
- the operator starts the server with `kyckr serve --egress-floor proxy`.

The floor is the weakest enforcement the operator allows. The default floor is
`os`, and `proxy` is weaker than `os`. A project whose `egress.enforcement` is
weaker than the floor does not start: `KY2113` names both values. With both
settings, `yckr --kw --k start` runs the guard without the operating-system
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
[ADR 0111](docs/adr/0111-yon-keeps-handler-processes-warm-by-default.md).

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
The server reads no environment variable for isolation. Warm values with
another mode, and Firecracker values outside Firecracker mode, are refused
with `KY2010`. Firecracker mode uses the same framed Handler Protocol,
deadlines, cancellation, bounded diagnostics, and response validation. It
currently rejects TypeScript with `KY2010` before it starts the driver. It
also rejects the prepared Java, PHP, Kotlin, C#, and Rust paths with
`KY2010`. The reason is that the driver contract has no boundary for
transferring their artifacts. On Windows, mode `firecracker` fails with
`KY2010` at startup, because Firecracker needs a Linux host with KVM and the
server cannot check the driver's file permissions there. The configured
control program and host must be qualified separately. Setting the property
alone does not prove hardware isolation. See
[ADR 0014](docs/adr/0014-environment-selected-yon-isolation.md).

## Migration from the released implementation

Run the compatibility analyzer before you switch a project:

```sh
yckr --kw migrate check path/to/project
yckr --kw migrate check path/to/project --json
```

The report classifies each finding as `supported`, `changed`, or
`unsupported`. It names a required action for every result that is not
supported. The neutral compatibility corpus compares route graphs, HTTP
status, and semantic browser output against the latest standalone binary. It
does not compare generated artifacts, because their internal shape is
intentionally different.

Tachyon's own breaking changes have automatic fixes:

```sh
yckr --kw migrate fix path/to/project
yckr --kw migrate fix path/to/project --write
```

The first command prints every change and every manual step. `--write`
applies the changes. The command deletes imports from `tachyon:behaviors`,
and turns an old root middleware class `Handler` into class `Middleware` with
`before(request)` and `after(request)` when its HTTP method functions all hold
the same code. It lists the rest as manual steps: imports that rename the
names, other middleware, and files that break the one-class rule, with the
split to do.

It also moves old configuration into `client/manifest.json` (ADR 0052). From
`tachyon.json` it adds `name` and `start_url` when the manifest has none, and
`id` and `version` as `tac.application`; it deletes `tachyon.json` only when
every value moved and the file did not change after planning. From
`tac.config.js` it copies static fields that are plain data (`application`,
`scripts`, `styles`, `cache`, `metadata`, `origin`). It never runs the file
and never deletes it: computed values, `postBundle` and the file itself are
manual steps with the exact place each value goes. A value that differs from
one the manifest already has is a manual step, never an overwrite.

### Upgrading a 26.36.01 app

`yckr --kw migrate fix --write` upgrades the app that 26.36.01's `yckr --kw init` made, with
no manual edits:

- A route file whose one class is marked `@Controller`, with static `GET`,
  `POST`, `PUT`, `PATCH` or `DELETE` methods, becomes a controller in
  `server/controllers/`. For example, `server/routes/yon.js` becomes
  `HomeController.js` for `/`. The controller is marked `@RequestRoute` and
  `@Public`, and the verbs become `@GetRoute` and similar instance methods.
- Plain markup in a page moves to `client/components/page/<name>/tac.html`,
  and the page places `<page-<name> />`. The root page uses `page/home`.
- A page's `tac.css` is split. The rules that the global foundation
  stylesheet accepts, such as `body` colours, fonts and resets, go to
  `client/shared/styles/<name>-page.css`, which is listed in `tac.styles`. The
  other rules become the component's `tac.css`.
- A page's `tac.js` moves to `client/shared/scripts/<name>-page.js`, which is
  listed in `tac.scripts`. This happens only when the app has one page,
  because `tac.scripts` runs on every page.
- If `client/manifest.json` does not exist, the fix creates it. If it exists,
  the fix leaves it alone and adds a manual step that names the entries to
  add.
- In `.env.example`, a name that `.env` cannot set (`YON_PORT`, `YON_HOST`,
  `YON_HOSTNAME`, `YON_SKIP_BUNDLE` and others) is commented out, with a note
  that says where the setting goes now. Another refused name gets a `YON_`
  name, for example `DATABASE_URL` becomes `YON_DATABASE_URL`. Values never
  change.
- `.env` is never written. `yckr --kw migrate check` lists each name in it that
  `yckr --kw --k start` refuses (`environment.env_name`, `KY2010`), with its replacement.
  Rename those yourself and keep the values.

`yckr --kw migrate check` also reports page markup that `yckr --kw bundle` refuses
(`view.page_markup`, `KY1309`).

## Verification

The canonical local gate is:

```sh
cargo fmt --check
cargo check --workspace --all-targets --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --features shipped --locked -- -D warnings
cargo nextest run --workspace --all-targets --features shipped --locked --no-tests=fail
cargo nextest run --workspace --all-targets --all-features --locked --no-tests=fail
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps --locked
cargo deny check advisories bans licenses sources
```

The tests run with [cargo-nextest](https://nexte.st/). `.config/nextest.toml`
retries a failed test once by default, and a test that passes only on the retry is
reported as flaky.

The matching `docs/PHASE_*_EVIDENCE.md` files record the browser,
compatibility, native, recovery, soak, performance, and release lifecycle
commands, with their results. Some claims need hardware or credentials that
are not available. Those claims stay open. Nobody infers them from reading the
source.

## Architecture and contribution

Start with:

- [CONTEXT.md](CONTEXT.md) for product language and invariants;
- [docs/architecture/OVERVIEW.md](docs/architecture/OVERVIEW.md) for the data
  path and dependency direction;
- [docs/PARITY_LEDGER.md](docs/PARITY_LEDGER.md) for compatibility decisions;
- [docs/ENGINEERING_STANDARDS.md](docs/ENGINEERING_STANDARDS.md) for the test,
  security, and review standard;
- [docs/testing/touch-x-run-y.md](docs/testing/touch-x-run-y.md) for the
  `bun run test:*` checks to run when you change a file;
- [CONTRIBUTING.md](CONTRIBUTING.md) for the contributor workflow;
- [docs/RELEASE_ENGINEERING.md](docs/RELEASE_ENGINEERING.md) for release and
  rollback policy.

A rollback across the mandatory-layer migration is one coordinated restore.
Restore the matching release binaries, the project sources from before
`yckr --kw migrate fix --write`, and `.tachyonrc` together. If you restore only one
of them, removed interpreter, shebang, or `Handler` fallback assumptions can
come back, or the older release can skip the new layout without an error. That
is not a supported rollback.
[Install a specific release, or roll back](#install-a-specific-release-or-roll-back)
says how to pin the older version.

The Rust implementation was written from scratch. The former JavaScript
framework and its test tree are removed. Compatibility gates compare Rust with
the immutable v26.30.04 release binary, using neutral fixtures in `corpus/`.
No Rust crate imports or copies private legacy internals.

## License

Tachyon is licensed under the terms in [LICENSE](LICENSE).
