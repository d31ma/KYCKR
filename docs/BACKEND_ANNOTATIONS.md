# Server Controllers and Required Constructor Dependencies

Paths that start with `<front-end>/` are in the front-end repository. In a path
or a name, `<front-end>` stands for its name.

The server supports controller and provider annotations at compile time. It does not
need a NestJS or Spring runtime dependency. Controllers in `server/controllers/`
are route entry points. Workers keep their separate `Handler` protocol.

Managed types use strict role names. KYCKR looks for them only in captured
entry scopes of the same language. There is no runtime package scanner and no
global dependency container.

## An endpoint without handwritten injection

`RequestRoute("/products")` declares the controller's base path.
`GetRoute` on a method makes it answer GET requests.
Providers live in the shared folder of their realm:

- `server/services`
- `server/stores`
- `server/clients`
- `server/setups`
- `server/entities`
- `server/delegates`

Every controller uses these shared providers. Controllers never compose with
other controllers. No `yon.*` marker or `OPTIONS.schema.json` file is needed;
both old forms are refused (ADR 0048).

`server/stores/CatalogStore.js`:

```javascript
@Store
@NeedsAll
class CatalogStore {
  all() { return [{ id: 1, name: 'Anvil' }]; }
}
```

`server/services/ProductsService.js`:

```javascript
@Service
@NeedsAll
class ProductsService {
  catalogStore;
  list() { return this.catalogStore.all(); }
}
```

`server/controllers/ProductsController.js`:

```javascript
@RequestRoute('/products')
@Public
@NeedsAll
class ProductsController {
  productsService;
  @GetRoute
  getProducts() { return this.productsService.list(); }
}
```

A provider outside its shared role folder fails validation. Put services in
`server/services/`, not under a controller or URL folder. `yckr --kw migrate fix --write`
converts safe old routing forms and reports any remaining manual steps.

These modules have no authored `Needs` list, no constructor and no import between
them. KYCKR does the following:

1. It validates their original paths.
2. It assembles the captured sources.
3. It infers the required provider fields.
4. It lowers them into its existing explicit constructor-call plan.

A shared service is one class. Each server invocation still owns its own graph of
instances. The leaf store also uses an empty constructor marker.

A Store is a contract that names its Entity, and KYCKR writes each of its
queries (ADR 0022 amendment). A service can inject configured server resources
through DataSource, Redis or ApplicationEventPublisher fields. See [managed storage](MANAGED_STORAGE.md) and
[application events](APPLICATION_EVENTS.md).

Run source annotations through `kyckr`, not directly through the language runtime.

Provider roles are shared by both realms. Controller route annotations,
`StreamRoute` included, belong to the server. `client/services/<Name>Service.js` is the behaviour that
a component view addresses by instance name (ADR 0030, ADR 0031).

You do not need a runtime annotation package. Ordinary dependencies must still
be available. The compiler recognizes NeedsAll on JS/TS managed
roles. The markers are global, so no example imports them (ADR 0046).

## Required-field inference

These rules apply to RequestRoute controllers, Service, HTTPClient and
Delegate types:

- `NeedsAll()` selects direct fields that are not initialized
  and not static. It keeps declaration order. It generates constructor
  assignments and provider tokens.
- `NeedsAll` takes no field list (ADR 0056). A list such as
  `NeedsAll('right', 'left')` is refused. The class declares no constructor.
- Initialized fields and static state are not selected. Defaults are kept.
  This is the same rule as on the client (ADR 0057): a field without an initial value
  is required, and a field with one is plain state. The server has no props, so
  every required field is a dependency.
- A required field and a `Needs` field are never null, so the build refuses
  one that is declared nullable with `YC1331` (ADR 0057 amendment): a
  TypeScript `store?:` or `store: T | undefined`, a Python `T | None` or
  `Optional[T]`, a PHP `?T $store`, a Kotlin, Dart or C# `T?` and a Rust
  `Option<Arc<T>>`. Write `store!: T`, `store: T`, `T $store`,
  `lateinit var store: T` (Kotlin), `late final T store;` (Dart) or
  `readonly T _store;` (C#). A field that may stay empty is plain state and
  has a starting value. `yckr --kw migrate fix --write` rewrites the simple cases.
- A field that holds an injected class uses the language's variable case
  (`YC1332`, ADR 0057 amendment): `orderStore` in JavaScript, TypeScript,
  Java, Kotlin, Dart and Go, `$orderStore` in PHP, `order_store` in Python,
  Ruby and Rust, `_orderStore` for a private or internal C# field and
  `OrderStore` for a C# property or a public or protected field. Only the
  case is checked, not the words. The name-based lookup of JavaScript
  (lowerCamel) and Ruby (snake_case) keeps working, because those are the
  same cases. The framework's `behaviors` field keeps its name. Go and Rust fields have no initializer, so every named Go
  field and every Rust field is required. A Ruby `#[NeedsAll]` class gets
  every `attr_reader`, `attr_accessor` or `attr_writer` field from the
  provider of the same PascalCase name (`attr_reader :order_store` needs
  `OrderStore`; `#[Needs]` with `#[Named("OrderStore")]` above the line names
  another one),
  and it writes no `initialize`.
- A required field without a provider stops the build. The message names the
  class, the field and the type, for example "Unresolved dependency
  MissingService: MoneyController needs field 'money' of type MissingService,
  but no provider MissingService is declared". The field is never `null` or
  `nil` at run time.
- Typed languages require an exact concrete provider type in the same
  assembled unit. Rust requires `Arc<Provider>` or `std::sync::Arc<Provider>`.
- JavaScript requires an exact lowerCamel match of the provider name:
  `MoneyService` maps to `moneyService`, and `HTTPClient` maps to `httpClient`.
  It does not guess from other field names. It does not choose between
  collisions.
- A selected dependency fails closed if it is missing, ambiguous, optional,
  generic, an interface or function-typed. This is bounded source analysis,
  not reflection.

Constructor generation needs a named body. A Rust leaf is
`#[NeedsAll] struct MoneyService {}`, with the marker on its
own line. Do not use a unit struct that ends in a semicolon. The compiler
generates `fn new`. Do not write another constructor next to the marker.
Go has no constructors. KYCKR builds a Go role as `&T{}` and assigns each
injected field (ADR 0045).
Constructors, inheritance and field shapes still follow the shared
constructor grammar.

Constructor inference does not:

- bind `Setting`;
- load configuration;
- inject primitive settings;
- instantiate DTOs (data transfer objects).

Separately, the reserved server provider tokens are `DataSource`, `Redis` and
`ApplicationEventPublisher` (ADR 0027, ADR 0031). JavaScript binds them by
field name. Every other language binds them by field type. Keep the explicit
ownership of `Behaviors.values`, `Behaviors.properties` and custom behavior
adapters.

## Language spellings

| Language | Required-constructor marker | Example dependency field |
| --- | --- | --- |
| JavaScript | `@NeedsAll` | `moneyService;` |
| TypeScript | `@NeedsAll` | `readonly money!: MoneyService;` |
| Python | `@needs_all()` | `money: MoneyService` |
| PHP | `#[NeedsAll]` | `public MoneyService $money;` |
| Java | `@NeedsAll` | `final MoneyService money;` |
| Kotlin | `@NeedsAll` | `val money: MoneyService` |
| C# | `[NeedsAll]` | `readonly MoneyService money;` |
| Rust | `#[NeedsAll]` | `money: Arc<MoneyService>,` |
| Dart | `@NeedsAll` | `final MoneyService money;` |
| Go | `// @NeedsAll` | `money *MoneyService` |

Each marker takes its own complete line, directly before the named
declaration. The website's Strict annotation layout guide has complete
entry-scoped role files for all ten languages.

Explicit `Needs` lists on a class and handwritten constructors are still supported when
you choose them instead of generated constructors. Their spellings are:

| Language | `Needs` list spelling |
| --- | --- |
| JS/TS | `@Needs(MoneyService)` |
| Python | `@needs(MoneyService)` |
| Java | `@Needs(MoneyService.class)` |
| Kotlin | `@Needs(MoneyService::class)` |
| C# | `[Needs(typeof(MoneyService))]` |
| PHP | `#[Needs(MoneyService::class)]` |
| Rust | `#[yon::needs(MoneyService)]` |
| Go | `// @yon::needs(MoneyService)` |

An explicit `Needs` list together with an explicit NeedsAll field
list keeps its earlier positional contract.

C++ is a server language for route controllers
(ADR 0099 (`<front-end>/docs/adr/0099-cpp-is-a-tac-webassembly-service-language.md`),
amendment of 2026-10-16). A C++ controller is a header-only `.hpp` file in
`server/controllers`, and its models are structs or `enum class` types in
`server/models/<Name>.hpp`. Markers are bare PascalCase standard attributes.
A class marker goes after the class key, and a method or parameter marker
leads its declaration:

```cpp
class [[RequestRoute("/products")]] [[Public]] ProductsController {
public:
    [[GetRoute("/{id}")]]
    Product getProduct([[FromPath]] std::int64_t id) { return find(id); }
};
```

A C++ controller reaches its collaborators with `[[Needs]]` reference
fields (ADR 0099 amendment of 2026-10-18). A `[[Service]]` lives in
`server/services/<Name>.hpp` and a `[[Delegate]]` in
`server/delegates/<Name>.hpp`, each one class named after its file. The field
type, or `[[Named("FastGreeterService")]]`, chooses the class; a
`[[NeedsAll]]` class gets every reference field without an initial value:

```cpp
class [[Service]] PriceService {
    [[Needs]] TaxDelegate& taxes;

public:
    int price(int net) const { return net + taxes.tax(net); }
};
```

`[[Lifetime("singleton")]]`, `"request"` and `"transient"` work as in the
other languages (see Scopes). `[[OnStart]]`, `[[OnStop]]`, `[[OnEvent]]`,
`[[Order]]` and `[[InBackground]]` run synchronously, and a plain
`ApplicationEventPublisher applicationEventPublisher;` field publishes with
`publishEvent(model)`. A worker in `server/workers/<name>.hpp` is a
`class Handler` with a `POST()` method, and `[[Schedule({...})]]` goes after
its class key. `[[ErrorHandler]]`, `[[HandlesError]]`, `[[ResponseStatus]]`
and `[[IdentityProvider]]` work as in the other languages (see Who may call a
route and Error handlers).

A C++ `[[Setup]]` is one class in `server/setups/<Name>.hpp` with
`static BehaviorAdapters configure(const BehaviorExecution& execution)`, and
it may add `[[WhenProfile]]` and `[[WhenSetting]]` (ADR 0099 amendment of
2026-10-18 for Setup and settings). `[[Settings]]` and `[[Setting]]`
go on models in `server/models`, as in C++ client code. A route binds the private
snapshot and opens a behavior context:

```cpp
yckr::json::JsonNode application = yckr::yon::YonApplication::snapshot();
CatalogSettings catalog = Behaviors::properties<CatalogSettings>(application);
BehaviorOptions options;
options.partition = "public-catalog";
options.profiles = {"production"};
BehaviorContext context = Behaviors::create<CatalogSetup>(options.withApplication(application));
```

A `[[Checked]]` struct in `server/models/<Name>.hpp` carries the field rules,
and `[[Check]]` on a parameter of that type (a service method, or a route
parameter next to `[[FromBody]]`) checks it before the method runs; a broken
rule answers 422 with every broken field and rule (ADR 0101). A
`[[Converter]]` class in `server/converters/<Name>.hpp` declares bodiless
`[[Convert]]` methods, and a `[[Needs]]` field reaches it.

C++ has the caching, retry, transaction and store markers on the server (ADR 0099
amendment of 2026-10-18 for caching, policies and stores). They follow the
C++ client rules: synchronous instance methods with a body, and
`[[CacheSettings]]` on the class. A class whose methods carry `[[Cached]]`,
`[[UpdateCache]]`, `[[ClearCache]]` or `[[AllOrNothing]]` keeps its adapters
in a `BehaviorContext behaviors;` field and opens it from a Setup; without the
field the build fails with `YC1371`. `[[Retry]]`, `[[MaxAtOnce]]` and
`[[PageDefaults]]` need no context:

```cpp
class [[Service, CacheSettings({"name":"prices","ttlMs":60000,"maxBytes":4096,"maxEntries":16})]] CatalogService {
    BehaviorContext behaviors;

public:
    [[Cached]]
    int price([[CacheKey]] std::string sku) { return static_cast<int>(sku.size()); }

private:
    [[OnStart]]
    void open() {
        BehaviorOptions options;
        options.partition = "catalog";
        behaviors = Behaviors::create<CatalogSetup>(options);
    }

    [[OnStop]]
    void close() { behaviors.dispose(); }
};
```

The Setup's `BehaviorAdapters` gives `caches`, `entities`, `authorize` (needed
when a cache is used) and `authorizeEntity` (needed when a Store runs a
query). `BehaviorMemory::cache()` and `BehaviorMemory::entities()` are
in-memory adapters that live as long as the process, which is one request.

An `[[Entity]]` is a struct in `server/entities` or `server/models` with one
`[[Id]]` field, and it may name any entity adapter. A route that returns an
Entity, or a model that holds one, needs the Entity in `server/models`. A
`[[Store]]` in `server/stores/<Name>Store.hpp` is a class of query methods
without bodies, and it may extend `yckr::Repository<ProductEntity, std::string>`.
KYCKR opens the Store's behavior context from its Setup (`ProductSetup` for
`ProductStore`, or the `"setup"` option), and a controller or service reaches
it with `[[Needs]] ProductStore& products;`.

A C++ `[[HTTPClient]]` is one bodiless class in `server/remotes/<Name>.hpp`.
Its request methods return the answer, because server C++ code is synchronous,
and they send through the `adapters.http` entry of the client's Setup
(`CatalogClient` uses `CatalogSetup` and the adapter `"catalog"`). A
`[[Gateway]]` method of the client takes and returns
`yckr::json::JsonNode`, and a `struct [[Topic]]` model in `server/models`
reaches listeners in the other files and languages (ADR 0099 amendment of
2026-10-18 for HTTP clients, gateways and topics):

```cpp
class [[HTTPClient("/api")]] CatalogClient {
public:
    [[GetRequest("/products/{id}")]]
    Product find([[PathVariable]] std::string id, [[RequestHeader("X-Tenant")]] std::string tenant) const;

    [[Gateway({"class":"server/services/ReportService.java"})]]
    yckr::json::JsonNode summarize(const yckr::json::JsonNode& period) const;
};
```

A C++ test unit is `server/tests/<Name>Test.hpp` with one class marked
`[[Test(<Name>TestSetup)]]`, and its TestSetup is
`server/tests/<Name>TestSetup.hpp` (ADR 0099 amendment of 2026-10-18 for
C++ test units). `yckr --kw --k test` builds it with `clang++` and runs it once. Each
case starts with new objects, and `construct<PriceService>()` gives the
class's `[[Needs]]` fields the `[[Fake]]` objects of the test. The markers
follow the [test-unit rules](BEHAVIOR_ANNOTATIONS.md#test-units).

A `[[StreamRoute]]` method returns `yckr::Generator<Model>` and a
`[[SocketRoute("/chat")]]` class holds a WebSocket (see below).

## C code in Go handlers (cgo)

A Go handler reaches a C library only through cgo. cgo is off unless
`server/application.json` sets it:

```json
{ "handlers": { "go": { "cgo": true } } }
```

```go
package main

// #include <string.h>
import "C"

import "net/http"

type Handler struct{}

func (Handler) POST(request *http.Request) any {
	return map[string]int{"length": int(C.strlen(C.CString("seven!!")))}
}
```

- A handler file that imports `"C"` starts with its own `package`
  clause, as above. Without one, KYCKR adds `package main;` on the first
  line, and Go then does not read the comment above `import "C"` as the
  C preamble.
- Without the property, a Go file with `import "C"` stops the build with
  `KY1378`, which names the file and the property.
- With it, the build uses the system C compiler (`/usr/bin/cc`,
  `/usr/bin/clang` or `/usr/bin/gcc` first, then `cc`, `clang` or `gcc` on
  `PATH`). With none, the build stops with `KY1379`.
- The build removes `CC`, `CXX`, `CGO_CFLAGS`, `CGO_CPPFLAGS`,
  `CGO_CXXFLAGS`, `CGO_FFLAGS`, `CGO_LDFLAGS` and `PKG_CONFIG` from its
  environment. `#cgo` lines in your own source are your own choice.
- C code runs with the handler's rights. KYCKR's in-language checks do
  not see inside it. The proxy-only outgoing rule does not hold for C
  code: set `egress.enforcement` to `os`, where the operating system
  confines the whole process. The handler environment list, the time
  limit and the output limits still hold. File access and memory have no
  limit, as for plain Go. In warm mode, C state stays between requests.
- `kyckr test` compiles every handler before it runs the units, so a
  `KY1378` or `KY1379` failure shows in `kyckr test` too, as in `serve`
  and `start`.
- cgo on Windows is not tested.

### Names that KYCKR's Go code already uses

KYCKR adds its own Go code to the Go handlers and tests of an app, and Go
allows each name only once. So the app may not declare a Go type with one of
these names:

- errors: `NotSignedIn`, `RoleMissing`, `IdentityCheckFailed`,
  `RequestRejected`, `BodyTooLarge`, `CheckRejected`, `UnexpectedError`,
  `BrokenRule` and `OutgoingHostRefusedError`;
- server types: `ApplicationEventPublisher`, `DataSource`, `DocumentWindow`,
  `JobProgress`, `NamedLock`, `OutgoingHosts`, `QueueDelivery`,
  `RedisTemplate`, `Relay`, `SocketPeer` and `SocketSession`;
- tests and the program: `Assert` and `main`;
- a name that starts with one of these words, followed by anything but a
  small letter: `Yon`, `yon`, `__Yon`, `__yon`, `kyckr`, `Behavior`,
  `Behaviors`, `NewBehavior` or `behavior`. So `BehaviorReport` is reserved,
  and `Yonder` is free.

The rule is the same for `serve`, `test`, `test --coverage` and
`handler invoke`, also when the app does not use the KYCKR type. It covers
controllers, services and the other annotated types, `server/models/`,
`server/errors/` and `server/shared/`. It does not cover
`server/packages/`: a package there has its own names. A reserved name stops
the build with `KY1380`, which names the file and the name, before the Go
compiler runs. Give the type another name.

## Calling another language

A managed role may declare a method that another language answers. The
method has no body. Its configuration names a class in another server language
or a program under `server/helpers/`:

| Language | Gateway spelling |
| --- | --- |
| JS/TS | `@Gateway({"class":"server/services/ReportService.java"})` |
| Python | `@gateway({"command":["ruby","server/helpers/report.rb"]})` |
| Java, Kotlin, Dart | `@Gateway({...})` |
| C# | `[Gateway({...})]` |
| PHP, Rust | `#[Gateway({...})]` |
| Go | `// @Gateway({...})` |
| C++ | `[[Gateway({...})]]` |

The arguments and the result are bounded JSON in the language's JSON value
type. Only one hop is allowed. `server/gateways/` is reserved for the units
that KYCKR generates for class targets. See
[Gateways](BEHAVIOR_ANNOTATIONS.md#gateways) and
[ADR 0042](adr/0042-a-gateway-method-calls-another-language.md).

## HTTP methods and scope

Controller endpoints are instance methods marked `GetRoute`, `PostRoute`,
`PutRoute`, `PatchRoute` or `DeleteRoute`. Method names start with the same verb:
`getOrders`, `GetOrders` or `get_orders`. In Python they take self, in Rust
&self, and in Go a receiver. A method path follows the class path.

`FromPath`, `FromQuery`, `FromBody`, `FromHeader`, `FromCookie` and
`FromIdentity` bind arguments. `FromIdentity` receives the identity of the
signed-in caller (see Who may call a route). One unmarked argument may receive the request in the language's own
type (ADR 0062): a Fetch `Request` in JavaScript and TypeScript,
`urllib.request.Request` in Python, a `Net::HTTP` request in Ruby,
`com.sun.net.httpserver.HttpExchange` in Java and Kotlin, `HttpRequestMessage`
in C#, `http::Request<Vec<u8>>` in Rust, a `package:shelf` `Request` in Dart and
`*http.Request` in Go. PHP has no request object: a PHP method takes no request
parameter and reads `$_SERVER`, `$_GET`, `$_POST`, `$_COOKIE` and `php://input`.
In C++ the request is `yckr::http::HttpRequestMessage`, taken as
`const yckr::http::HttpRequestMessage& request` (ADR 0099). Every other
parameter of a C++ route names its source, and a second parameter without a
source marker fails with `YC2015`. A C++ route method may be private, a static one fails with
`YC2015`, and a parameter with a default value fails too: write
`std::optional<T>` and choose the value in the method.
`YonRequest` and `YonResponse` are removed and refused at build time. Declared types
validate input before the method runs; model return types validate its answer.
Model records reject undeclared fields, including nested records and list
elements. Required fields must be present and optional fields may be absent.
A field is optional when its type says so: `Optional<T>` in a Java record,
`T?` in Kotlin, C# and Dart, `T | None` in Python, `name?: T` in TypeScript.
The schema publishes `additionalProperties: false`. Explicitly untyped (`any`)
values remain open. The same rule applies to requests and responses. Fields
of a parent model (`extends`, a Python base class, a Go embedded struct) are
part of the record. When a parent is not in `server/models/`, or a field type
cannot be read, the record accepts extra fields instead of refusing them.
In Python, a field of a server model may be a `datetime`, `date` or `time`,
also optional or in a list. It is ISO 8601 text in JSON, such as
`2026-12-29T18:22:30Z`, `2026-12-29` or `18:22:30`; other text is refused.
The code gets the Python value and returns one, in routes, streams, sockets
and jobs. Date fields need Python 3.11 or later; on an older version the
handler fails with a message that says so. Up to 9 digits after the second
are accepted; Python keeps 6 and cuts the rest. A value without a time zone
stays without one, and UTC is written as `+00:00`, not `Z`.
A Python route may also read these types from the path, the query, a header or
a cookie, and a query may read a list of them; wrong text answers 400. In a
query, write the `+` of a time zone as `%2B`.
JavaScript uses JSDoc types. Input mismatches return 400; response mismatches
return 500. `OPTIONS` publishes the generated schema of the routes on the
path that the caller may call, after the access rule (see Who may call a
route), and `HEAD` uses GET unless the class has a `@HeadRoute` method (see
Files, raw answers, jobs and host lists below).
Unsupported verbs on known paths return 405 with Allow. See
[ADR 0048](adr/0048-yon-routes-come-from-annotations.md).

### A variable for the rest of the path

A route path may end with a variable that takes the rest of the path, slashes
included. Write three dots after its name:

```javascript
@RequestRoute('/{bucket}')
@Public
class ObjectsController {
  /**
   * @param {string} bucket
   * @param {string} key
   * @returns {string}
   */
  @GetRoute('/{key...}')
  getObject(@FromPath bucket, @FromPath key) {
    return `${bucket}: ${key}`
  }
}
```

`GET /photos/summer/cat.jpg` gives `photos` and `summer/cat.jpg`.

- The variable must be the last part of the path, so a path has at most one.
- An exact route and a one-part variable such as `{id}` win over it.
- It does not match an empty rest. Give `/photos` its own route.
- A `/` at the end stays in the value: `/photos/summer/` gives `summer/`.
- The path chooses the route first, and the method second. With
  `GET /files/{id}` and `PUT /files/{path...}`, a `PUT /files/a` gets 405.

The value is decoded once, so `%252e` becomes the text `%2e`. The server
answers 400, and the route method does not run, when the value:

- has a part that is `.` or `..`, plain or encoded;
- has an encoded slash (`%2F`), a backslash, a control character or an empty
  part (`a//b`);
- is not valid percent-encoded UTF-8 text;
- is longer than 1024 bytes after decoding;
- starts with a drive letter such as `C:`. This rule holds on every system,
  because the same route must be safe on Windows.

The refusal is a `RequestRejected` with the part `path`, so an error handler
can shape it. The access rule of the route runs before it. The command
`kyckr handler invoke` gives the same 400 for such a `--target`.

A one-part variable accepts neither `.` nor `..`, plain or encoded. Such a
request matches no route and gets 404. A one-part variable still accepts a
value such as `C:`. Neither form refuses other special Windows file names,
such as `CON`. Check them yourself before you use a value as a file name.

Scopes:

- Controllers default to request scope. Other managed providers default to
  singleton scope. Both reuse one instance per token, but only inside the
  current invocation.
- Lifetime("transient") creates a new instance for each resolution.
- Shared diamonds keep their identity within a scope. Transient edges do not.
- Singleton-to-request capture, cycles and missing tokens fail before
  execution.
- No instance lasts across HTTP requests, worker ticks or independent
  invocations.
- C++ follows the same scopes. A `[[Needs]]` field is a reference that the
  invocation's container fills before the constructor body runs, so the
  container owns every object and destroys them in reverse order after
  `OnStop`.

## Files, raw answers, jobs and host lists

These markers serve big files, S3-like answers, long work and outgoing
hosts that change while the app runs. Each marker has the same spelling
rules as the other markers: `@Name` in most languages, `[Name]` in C#,
`[<Name>]` in F#, `#[Name]` in PHP, Ruby and Rust, `[[Name]]` in C++,
`// @Name` in Go, `-- @Name` in Lua and snake case in Python
(`@starts_job`, `from_jobs`, `@changes_outgoing_hosts`, `from_body_file`).

| Marker | On | What it does | Settings and codes |
| --- | --- | --- | --- |
| `@FromBodyFile` | one parameter (text) | Gets the path of a private temporary file with the exact request body, any bytes, past `server.maxbody`. The file is deleted after the answer; move it to keep it. | `handlers.bodyfile.*` (more time for a slow drive: `longcalls`); 413, 503, 507, 408; `KY2210` |
| `@FileAnswer("name")` | a route method that returns a path | Sends the file at that path inside the folder `handlers.files.name`, in 64 KiB pieces, with one byte range (206 or 416), ETag and date checks (304) and `HEAD`. A path that leaves the folder gets 404. | `handlers.files.<name>`; `KY2211` |
| `@HeadRoute` | a route method | Answers `HEAD` itself and may send its own `Content-Length` with no body. Without it, `HEAD` runs the `GET` method. | none |
| `@Job({...})` | a worker class in `server/workers` | Makes the worker a job. Its `POST` input is the model that the `@StartsJob` route returns (`YC1504` when the two types differ). | `mostseconds`, `mostatonce`, `mostwaiting`, `restart`, `startwithserver`, `restartafterseconds`; `handlers.jobs.keep`, `handlers.jobs.mostrestarts`; `KY2230` |
| `@StartsJob("job")` | a route method | The return value is the job input. Answers 202 `{id, job, state}`. The method may refuse: Go returns `(Model, error)`, Rust returns `Result<Model, E>`, and the other languages throw an error. Then no job starts, and the `@HandlesError` method for that error answers (500 without one). A full queue answers 503 with `Retry-After` (`KY2234`); jobs turned off answer 503 (`KY2236`). | needs `@SignedIn`, or `@Allow` with a role |
| `@StartsJob("job")` | the `POST` method of a `@Schedule` worker | The return value is the job input, and an empty value starts no job. The worker does not wait for the job. A full job ends the worker run well, without a log line (ADR 0167). | `YC1505` for a wrong use |
| `@StopsJob("job")` | a route method that returns a job id | Stops that job. Answers 200 `{id, job, state}`; an id of another job, or of another person's job on a `@SignedIn` route, gives 404 (`KY2235`). | needs `@SignedIn`, or `@Allow` with a role |
| `@ClearsJobs("job")` | a route method | Removes the finished jobs that the caller may see from the list. Answers 200 `{job, cleared}`. Waiting and running jobs stay. | needs `@SignedIn`, or `@Allow` with a role |
| `@FromJobs("job")` | one parameter (a list of models) | Gets the job's list `[{id, state, started, ended, title, error, progress}]`. On a `@SignedIn` route it has only the caller's own jobs. The input is never in it. | needs `@SignedIn`, or `@Allow` with a role |
| `@ChangesOutgoingHosts("group")` | a route method that returns a list of `{host, port}` | Replaces the host list of the group with the answer. A refused list answers 422 (`KY2221`) and nothing changes. Go may also return `([]Model, error)`: with an error nothing changes, and the `@HandlesError` method for that error answers. | `outgoing.runtime.<group>`, `kyckr serve --allow-runtime-hosts <group>`; `KY2220` |

A route that answers XML or other text returns the language's raw answer
with its own status and headers; see
[RAW_AND_FILE_ANSWERS.md](RAW_AND_FILE_ANSWERS.md). Jobs are described in
[JOBS.md](JOBS.md), and run-time host lists in
[ADR 0149](adr/0149-a-marked-route-changes-outgoing-hosts-in-a-declared-group.md).

A job worker's `POST` gets the job input as its model, in every language.
In JavaScript and TypeScript it is a plain object:

```ts
import type { Mirror } from '/models/Mirror.ts';

@Job({"mostseconds":60})
export class Handler {
  static POST(mirror: Mirror): object {
    if (mirror.name !== 'photos') {
      throw new Error('the job input did not arrive')
    }
    return { name: mirror.name }
  }
}
```

In Go the worker names the model as its one parameter:

```go
import "errors"

// @Job({"mostseconds":60})
type Handler struct{}

func (Handler) POST(mirror Mirror) (Mirror, error) {
	if mirror.Name != "photos" {
		return mirror, errors.New("the job input did not arrive")
	}
	return mirror, nil
}
```

All languages except Go and C++ also accept `POST(request, model)`. "The job
input" in [JOBS.md](JOBS.md) has the form for each language.

The server checks the input with the rules of a request body before the
worker runs. An unknown field, a missing field or a wrong type ends the job
as `failed` with the text `The job input does not fit: ...`. The worker does
not run, and the job is not run again. In Go, a field may be missing when it
is a pointer or has `omitempty`. A Go worker that is not started by a route
may still take `request *http.Request` or `request *yonRequest`.

The tests in `job_workers/` have one file for each language. Each file has a
worker that takes its model.

Example in Java (the test `job_languages.rs` has the same controller in all
15 languages):

```java
@RequestRoute("/mirrors")
@Allow(Admin.class)
class MirrorsController {
    @PostRoute
    @StartsJob("mirror")
    Mirror postMirror(@FromBody Mirror input) {
        return input;
    }

    @GetRoute
    List<Run> getMirrors(@FromJobs("mirror") List<Run> runs) {
        return runs;
    }

    @PostRoute("/hosts")
    @ChangesOutgoingHosts("buckets")
    List<Endpoint> postHosts(@FromBody List<Endpoint> hosts) {
        return hosts;
    }
}
```

### Try a new outgoing host before you save it

A method with `@ChangesOutgoingHosts` can call a host that is not in the
list yet. In Go, `OutgoingHosts{}.Try` returns an `*http.Client` that
reaches only the hosts that this request tried:

```go
// @PostRoute("/hosts")
// @ChangesOutgoingHosts("buckets")
func (controller *MirrorsController) PostHosts(
	// @FromBody
	hosts []Endpoint,
) []Endpoint {
	for _, host := range hosts {
		controller.check(host)
	}
	return hosts
}

func (controller *MirrorsController) check(host Endpoint) {
	client, err := OutgoingHosts{}.Try("buckets", host.Host, host.Port)
	if err != nil {
		panic(err)
	}
	answer, err := client.Head("https://" + host.Host + "/")
	if err != nil {
		panic(err)
	}
	answer.Body.Close()
}
```

- The answer is the whole new list, so keep the hosts that stay in it.
- Use the returned client. Another client still gets 403 from the guard.
- `TryLocal` is for a host that needs `"local": true` in the list.
- The host follows every rule of the group: ports, networks, `local` and
  `most`. A refused host gives an `OutgoingHostRefusedError` with the reason.
- The client stops working when the request ends. The host stays reachable
  only when the answer holds it. After an error the old list stays in force.
- `kyckr test` has no server, so `Try` always refuses there.
- A `@Schedule` worker with `"changesOutgoingHosts":"buckets"` may try hosts
  and answer a new list in the same way
  ([ADR 0168](adr/0168-a-scheduled-worker-changes-the-outgoing-hosts-of-a-group.md)).

The reasons and the threat model are in
[ADR 0165](adr/0165-a-marked-route-tries-a-new-outgoing-host-in-its-own-request.md).

## Responses, streams and boundaries

All ten languages may return ordinary JSON-compatible data. The adapter
serializes it once, with status 200 and Content-Type application/json.
Strings stay JSON strings, even when they contain JSON text.

For a custom status, headers, redirects, raw bodies and relay answers, answer
with the language's own response: a Fetch `Response`, an
`(HTTPStatus, headers, body)` tuple in Python, a `[status, headers, body]` array
in Ruby, `http_response_code()`, `header()` and `echo` in PHP, a write on the
same `HttpExchange` (`getResponseHeaders()`, `sendResponseHeaders()`,
`getResponseBody()`) in Java and Kotlin, `HttpResponseMessage` in C#,
`http::Response<Vec<u8>>` in Rust, a `package:shelf` `Response` in Dart and
`*http.Response` in Go. A C++ route returns a value, which answers 200 as
JSON, or `void` or an empty `std::optional`, which answers 204. It may also
return `yckr::http::HttpResponseMessage`, which sets its own status,
headers and content, and `[[ResponseStatus(201)]]` sets another success
status for a plain value (ADR 0099). A route method that declares no value answers 204 with no body and no
Content-Type when it succeeds, in every language: `void`, `Unit`, `unit`,
`None`, `()`, `nil`, `Task`, `ValueTask`, `Promise<void>`, a JSDoc or YARD
`@returns {void}`, or in Go only `error` or no result. A status that you
write with `@ResponseStatus` replaces the 204; the body stays empty. In Go, Rust and
Kotlin a controller method with no written result type declares no value
too. A returned error takes the usual error path. A declared value that is
null at run time, such as a nil pointer, `null` or `None` from an `Object`
or `any` method, still answers 200 with the JSON body `null`. A Go route may
return `*http.Response` or `(*http.Response, error)`; KYCKR sends the native
answer as it is and does not check its body as JSON. Rust handlers build with Cargo and the `http` crate; Dart
handlers fetch `shelf`. An explicit Content-Type: text/html passes through
without interpolation or rendering. The client stays client-rendered.

A C# or F# route or `@HandlesError` method may be asynchronous. KYCKR waits for
its `Task`, `Task<T>`, `ValueTask` or `ValueTask<T>` and then answers with the
value. An error inside the task of a route takes the usual error path. A route or
a scheduled worker with `@StartsJob` may return a task of its model too. The job
starts with the value of the task, and a task that fails starts no job. A route
with `@StopsJob` may return a task of its job id. Support for ordinary asynchronous methods
in the other compiled languages is separate from generator streams.

Use standard JSON codecs where they exist:

- Java and Kotlin expose Json.parse and Json.stringify.
- C# can use System.Text.Json directly.
- Rust Json::parse and Json::stringify return Result and keep errors. Return
  Json or a supported Into<Json> value (maps, lists, strings, primitives,
  Option or unit).
- Go returns nothing, any value the runtime can encode as JSON, an `error`,
  or `(value, error)`. A `*http.Response` answers as it is. A plain Go
  `Handler` method may also leave out the request parameter.

KYCKR rejects malformed JSON. It never silently replaces it with an empty
object. See ADR 0026.

Streaming uses native generator syntax in JS/TS/Python/PHP/Kotlin/C#/F#/Dart/Ruby,
`coroutine.yield` in Lua, a range-over-function iterator in Go: the method
returns `iter.Seq[Model]`, or `iter.Seq2[Model, error]` when the stream can fail,
and an `Iterator` in Rust: the method returns `impl Iterator<Item = Model>`, or
`impl Iterator<Item = Result<Model, E>>` when the stream can fail,
and `yckr::Generator<Model>` with `co_yield` in C++.
`StreamRoute` marks the method: it answers GET requests with server-sent events,
and the method name starts with `stream` (`streamTicks`, `StreamTicks`,
`stream_ticks`). A generator under `GetRoute` is refused, and so is the retired
`Stream`; `yckr --kw migrate fix --write` converts `GetRoute` with `Stream`. The server
sends `event: end` when the method finishes before its deadline (ADR 0058). Python supports
synchronous generators, not async generators. Java and Groovy return a `Stream` or an `Iterator`. The existing limits for
deadline, output, cancellation and process-tree cleanup apply. Delegate
grants no extra process permissions. Outside programs use explicit relay
calls or a Gateway command.

### Streams resume after the last event id

A stream that a page keeps open (live updates) is a chain of short
connections, not one long one (ADR 0154). The rules:

- The server first sends `retry: 1000`, so the browser waits one second
  before it reconnects.
- Every event has `id: <n>`. The number starts at 1 and goes up by 1.
- A request with a `Last-Event-ID` header starts the numbers at that value
  plus 1. A client that cannot set headers (a new `EventSource`) passes the
  same value as the query value `lastEventId`, for example
  `/feed?lastEventId=41`. When both are present, the header wins.
- The value must be 1 to 20 digits and fit a 64-bit whole number. Any other
  value, in the header or the query, gets `400` before the handler runs. The
  server never writes the value to a log.
- The handler reads the `Last-Event-ID` header and continues after that
  event. The server puts the chosen value there, also when it came from the
  query. In Go: `request.Header.Get("Last-Event-ID")`. Without it, the
  handler starts at the beginning.
- An id is not a secret. It can appear in URLs, browser history and proxy
  logs, so it must never carry private data: it is only a number.
- At `handlers.deadlineseconds`, the server closes the connection with no
  `end` and no `error` event. A Go handler that stops because its request
  context ended also gets this clean close. The browser's `EventSource`
  reconnects by itself and sends `Last-Event-ID`.
- The 64 MiB and 100,000 event limits count per connection. The event that
  would pass a limit is not sent; the connection closes in the same clean
  way, and the next connection continues after the last id (`KY2121` in the
  server log).
- `event: end` means the handler finished before its time: do not reconnect.
  `event: error` means it failed.
- For a heartbeat, the handler yields its own small event, for example every
  15 seconds. It counts as an event and has an id.

`SocketRoute("/chat")` marks a controller class that keeps a WebSocket open
(ADR 0060). It works like Jakarta's `@ServerEndpoint`: KYCKR starts one
handler process for each connection, so the class's fields hold that
connection's state. `OnOpen(session)`, `OnMessage(session, message)`,
`OnClose(session)` and `OnError(session, error)` mark its methods; only
`OnMessage` is required, and each marker is used at most once. The message
parameter has a model type, and KYCKR checks every message against it
before the method runs. `session.send(message)` answers,
`session.close()` closes, and `session.openSessions()` lists every open
connection of the same path. Guards fail closed: JSON text only (1003 for
binary, 1007 for a message that does not fit), 64 KiB per message (1009),
32 open sockets for the server (503), five idle minutes (1001), one hour per
connection, the page's own origin only (403), and 426 for a plain request.
When OnOpen or OnMessage fails, OnError runs and the socket stays open, as in
Jakarta; the error text goes to the server log, not to the browser.
Every server language holds a socket, because its runner or prelude reads the
socket frames while the class runs. Each language names the session methods in
its own style: `open_sessions()` in Python, Ruby and Rust, `OpenSessions()` in
Go and C#, Jakarta's `getOpenSessions()` in Java, and `openSessions()` in
JavaScript, TypeScript, Kotlin, PHP, Dart and C++. In Go, `session.Request()`
returns the request that opened the socket as a `*http.Request`, with the
query string and headers. A method that throws, panics or
returns an error (Go, Rust) counts as a failure. A C++ socket method returns
`void` and takes a `SocketSession&`. ADR 0060 lists each
language's marker and session shape.

A relay program's deadline is the time left in the request, shared by every
relay in that request. The handler sees that time as `request.deadline_ms`:
the milliseconds left when the supervisor wrote the request, minus the
cancellation grace. A relay program gets the baseline environment, the
explicit allowlist, `KYCKR_HANDLER_PROTOCOL` and its handler's `NO_PROXY`
values, never `APPLICATION_JSON`, `KYCKR_APPLICATION_JSON` or a
`KYCKR_RESOURCE_*` value. The baseline differs by platform (see
docs/THREAT_MODEL.md). Removing these values prevents accidental inheritance;
it is not a sandbox, because a program that runs as the same user can still
read its parent's environment and the project's files. Every relay failure reaches the handler as HTTP 502
with the one fixed message `Component invocation failed.`

On Windows, a PHP relay writes the whole request to the program before it
reads the answer, which comes back through a pipe. A short-lived PowerShell
watchdog ends the program's process tree at the deadline, because PHP cannot
read a Windows pipe without waiting. So a Windows PHP relay program that
writes more than one pipe buffer of output before it has read all of its
input waits until the deadline and answers 502. Read the whole request first.
The watchdog needs PowerShell to start: about 0.2 s on x64, and 1.5 to 3 s on
Windows ARM64, where PowerShell started from x64 PHP runs under emulation. The
relay reads the answer only after the watchdog is armed or the program has
exited, so a program that writes more than one pipe buffer before it exits
waits for the watchdog. When the deadline comes first, the relay ends the
program and answers 502 on time, and the watchdog ends the rest of the
program's process tree once it has started.

## Request headers a handler receives

- A handler gets every request header whose value is UTF-8 text, in every
  handler language. Values that are not ASCII, such as `Zoë`, arrive too.
- A request with any header value that is not valid UTF-8 (for example the
  Latin-1 byte `0xEB`) never reaches a handler, a job route, a topic stream or
  a socket. The server answers `400` with `KY2238` before any route runs,
  on the main listener and on every second listener of a controller group.
  The log and the answer name no header value (ADR 0162).
- So a missing header in a handler always means the caller did not send it.
  A header can never disappear on the way.
- Header names are always ASCII tokens: the HTTP parser refuses other names
  before KYCKR sees the request.

## Who may call a route

Every route says who may call it (ADR 0068). KYCKR refuses every route by
default, like Spring Security.

- `@Public`: anyone may call the route.
- `@SignedIn`: any signed-in user may call it.
- `@Allow(Admin, Editor)`: only a signed-in user with one of these roles may
  call it. A role is a type, an empty class in `server/roles/<Role>.<ext>`:
  `Admin.class` in Java, `Admin::class` in Kotlin and PHP, `typeof(Admin)` in
  C#, the bare name elsewhere. Rust writes `#[Allow(Admin)]`; `#[allow(...)]`
  stays a Rust attribute.

Write the rule on the controller class, on a route method, or on both; the
method wins. A `@SocketRoute` class takes the rule on the class. A route
without a rule stops the build with `YC1322`, and no setting turns this off.

One class marked `@IdentityProvider`, in
`server/controllers/<Name>IdentityProvider.<ext>`, says who is signed in. Its
method `identify` (`Identify` in C# and Go) takes the native request (or one
`@FromHeader`, `@FromCookie` or `@FromQuery` value) and returns the user and
their role names, `{"user": "ada", "roles": ["Admin"]}`, or no value. The
server calls it before every `@SignedIn` or `@Allow` route, whatever the
language of the route, and answers 401 without an identity, 403 without one
of the roles and 500 when `identify` fails. The route method does not run in
these cases. An `@ErrorHandler` method for `NotSignedIn`, `RoleMissing` or
`IdentityCheckFailed` can shape the body of these answers (see "Answers
that KYCKR makes itself" below). A guarded route without an identity provider, or two identity
providers, stops the build with `YC1323`. In C++ the method is
`std::optional<Identity> identify(const yckr::http::HttpRequestMessage& request)`
and returns `std::nullopt` when nobody is signed in.

### A route receives the caller's identity

A `@SignedIn` or `@Allow` route method can take the object that `identify`
returned for this request as an argument (ADR 0143). Mark the parameter with
`FromIdentity`, in the spelling of the language: `@FromIdentity` in
JavaScript, TypeScript, Java, Groovy, Kotlin and Dart,
`Annotated[Identity, from_identity]` in Python, `// @FromIdentity` on the
line before the parameter in Go and `-- @FromIdentity` in Lua,
`#[FromIdentity]` in Ruby, PHP and Rust, `[FromIdentity]` in C#,
`[<FromIdentity>]` in F# and `[[FromIdentity]]` in C++.

```ts
@GetRoute
getMe(@FromIdentity caller: Identity): string {
  return caller.user;
}
```

The parameter type is a model in `server/models/` whose fields are the
fields `identify` returns: at least `user` and `roles`, and any other
fields your provider adds. The server checks the identity against the model
like a body. The identity provider is still called once per request.

- One `FromIdentity` parameter per method, and only on a route or stream
  method. An identity provider, a worker, a socket method or a gateway with
  it stops the build with `YC2015`.
- A route whose rule is `@Public` cannot take it: a public route does not
  ask who is calling. The rule on the method wins over the rule on the
  class. The build stops with `YC1322`.
- An identity that does not fit the model is a server defect, not a bad
  request: the server answers the fixed 500
  `Handler execution failed. Reference: <id>.` (the built-in case
  `UnexpectedError`), the method does not run, and stderr gets one line
  `{"event":"route.identity_mismatch","request_id":...,"route":...}`
  without any identity value.
- The identity is not part of `/api.json`, the `OPTIONS` schema, any log
  line or the request that asks an error handler for a body.

A `@Topic` model in `server/` says who may read its stream
(`/.tachyon/topics/<name>`) with the same three markers, written next to
`@Topic` in the spelling of its language (ADR 0061): for example `@public`
in Python, `// @SignedIn` in Go, `/** @Allow(Admin) */` in TypeScript,
`[<Public>]` in F# and `struct [[Topic]] [[SignedIn]] OrderPlaced` in C++.
A server topic without a rule stops the build with `YC1322` (`YC1322` for a
C++ model), and every
language that declares one topic writes the same rule. The server answers
404 for a topic that no server model declares, and runs the identity
provider before it opens a `@SignedIn` or `@Allow` topic. An `OPTIONS`
request answers after the same check, with the routes the caller may call.

## Error handlers

An error handler turns a typed controller error into a public answer. You
write the answer once, not in every route (ADR 0051).

- An error type is a native error class or type. It lives in
  `server/errors/<Type>.<ext>` and has no KYCKR annotation.
- An `@ErrorHandler` class lives in
  `server/controllers/<Name>ErrorHandler.<ext>`. A project may have several.
  Every controller of the same language uses them.
- `@HandlesError` goes on an instance method. Without an argument, the
  declared type of the first parameter is the error that the method handles.
  JavaScript declares it with JSDoc: `@param {OrderNotFound} error`. An
  optional second parameter receives the request. The method name is free.
- `@HandlesError(OrderNotFound, OrderConflict)` lists several error types that
  one method handles with one status. The first parameter then has the
  language's root error type, such as `Error`, `Exception` or Go's `error`.
  Write the bare type names; Go may write `*OrderNotFound` and Rust
  `&OrderNotFound`. C++ does not take a list yet.
- `@ResponseStatus` on the method sets a status from 400 to 599. The default
  is 500.
- The method returns a model or a response. `/api.json` and `OPTIONS` list
  each error type, its status and its answer shape. KYCKR checks the answer
  as [Which error answers are checked](#which-error-answers-are-checked) says.

`server/errors/OrderNotFound.js`:

```javascript
class OrderNotFound extends Error {}
```

`server/controllers/OrdersErrorHandler.js`:

```javascript
@ErrorHandler
class OrdersErrorHandler {
  /**
   * @param {OrderNotFound} error
   */
  @HandlesError
  @ResponseStatus(404)
  missing(error) {
    return { code: 'order-not-found' }
  }
}
```

`server/controllers/OrdersController.js`:

```javascript
@RequestRoute('/orders')
@Public
class OrdersController {
  @GetRoute
  getOrder() {
    throw new OrderNotFound('order 42')
  }
}
```

`GET /orders` answers 404 with `{"code":"order-not-found"}`.

One Go method for two error types:

```go
// @HandlesError(*OrderNotFound, *OrderConflict)
// @ResponseStatus(409)
func (handler *OrdersErrorHandler) Answer(failure error) Problem {
	return Problem{Code: "order-refused"}
}
```

How KYCKR chooses a method:

- The nearest type wins. A handler for a subclass runs before a handler for
  its base class, whatever the file or declaration order.
- Go uses `errors.As`, so a wrapped error matches too. A concrete error type
  wins over a catch-all `error` parameter.
- Rust matches the error type of the controller method's `Result`. The
  parameter borrows it, such as `error: &OrderNotFound`. A
  `Box<dyn Error>` result matches through the boxed error.
- C++ sorts its `catch` clauses so that the most derived type comes first.
  The parameter is a const reference, such as `const OrderNotFound& error`.
  A C++ error type derives from `std::exception`, a standard error such as
  `std::runtime_error`, or another error type in `server/errors/`.
- Two methods for the same error type are refused, also across handler files.
  A type listed twice in one handler class stops the build with `YC2016`.

Safety:

- An error that no method handles keeps the fixed 500 answer, unless a
  method names `UnexpectedError` (see below). The error of a `@Check`
  parameter is the exception: it answers `422` with the broken rules
  ([ADR 0101](adr/0101-check-rejections-answer-422-problem-details.md)).
- An error thrown inside a handler method also gets the fixed 500 answer.
  KYCKR does not call a handler again for it.
- Nothing from the error, such as its message or stack, reaches the client.
  Only the value that the handler returns does.
- The order is: controller, then the error handler, then middleware `after`.
- Error handlers cover controller methods and the services they call. They
  do not cover middleware, workers, provider construction or client code.

### Which error answers are checked

When an error handler declares a status, KYCKR checks every route answer
with that status, also one that the route method builds itself. A JSON answer
must match one of the error handlers' return types for that status. If it does
not, the client gets a 500 and the server logs `route.answer_mismatch`.

KYCKR reads the `Content-Type` of the answer to decide. The rule is the same
in every language:

| Error answer | Checked |
| --- | --- |
| `application/json`, `text/json`, or a type that ends with `+json`, such as `application/problem+json` | yes |
| no `Content-Type` | yes, because KYCKR sends it as `application/json` |
| any other type, such as `application/xml`, `text/plain` or `text/html` | no |
| an empty body, with any type or none | no, but see the log line below |
| a body that is sent in pieces, such as a Go `*http.Response` with `ContentLength: -1` | no |

An answer that is not checked is sent as it is, with its status and headers.
A success answer follows the same `Content-Type` rule. Upper and lower case do
not matter, and parameters such as `charset` are ignored.

An empty body can be a mistake. When an error handler names a model for the
status, and a JSON answer or an answer without a `Content-Type` has no body,
the server writes one `route.error_answer_empty` line to its log. The line
names the request, the method, the handler file and the status. The client
still gets the answer as it is. A `HEAD` route and a body that is sent in
pieces write no line.

The shape is checked only when the return type names it, such as a model. An
inline JSDoc type such as `{{ code: string }}` accepts any JSON value.

Some native types add their own type: `new Response(text)` in JavaScript and
TypeScript sets `text/plain`, so that answer is not checked.

The check finds mistakes in your answers. It is not a filter for private data:
do not put private details in an error answer of any type.

### Answers that KYCKR makes itself

KYCKR answers some requests before or around your code. Name one of
these seven built-in error types on a `@HandlesError` method to shape the
body of that answer. KYCKR keeps the status, so the method takes no
`@ResponseStatus` (ADR 0142).

| Type | Status | When | Fields |
| --- | --- | --- | --- |
| `NotSignedIn` | 401 | a `@SignedIn` or `@Allow` route without an identity | `reference` |
| `RoleMissing` | 403 | signed in, but none of the route's roles | `reference` |
| `IdentityCheckFailed` | 500 | the `@IdentityProvider` failed | `reference` |
| `RequestRejected` | 400 | a path, query, header, cookie or body value is missing or has the wrong type, or the body is not JSON | `reference`, `part`, `field`, `message` |
| `BodyTooLarge` | 413 | the body is larger than `yon.server.maxbody` | `reference`, `limitBytes` |
| `CheckRejected` | 422 | a `@Check` argument breaks `@Checked` rules | `reference`, `violations` (each a `BrokenRule` with `field` and `rule`), `truncated` |
| `UnexpectedError` | 500 | the route could not answer: an error no other method takes, an error inside an error handler, or a crash | `reference` |

`reference` is the request id, the same value as the `x-yckr-request-id`
header. Field names follow the language's style (`limit_bytes` in Python,
Ruby, Rust and Lua; `LimitBytes` in Go and C#). The types need no file in
`server/errors/`, and an app error type may not use one of these names or
`BrokenRule`.

```go
// @HandlesError
func (handler *OrdersErrorHandler) SignInNeeded(failure *NotSignedIn) Problem {
	return Problem{Code: "not_signed_in", Message: "[MS0001]: Sign in again."}
}
```

- Without a method for a type, the answer stays exactly as before.
- Only a method that names the exact type receives it. A method for the
  root error type (`Error`, `Exception`, `error`, `std::exception`) never
  does, and it no longer takes the `@Check` error either: the 422 follows.
- The handler never sees credentials, the identity provider's error, the
  request body or the error that led to `UnexpectedError`. It sees the
  method, path, query and the other headers.
- If the method fails, or its answer does not fit its declared type, the
  plain answer is sent and the server logs `error_handler.failed`.
- The method may return a native response in another type, such as XML.
  KYCKR keeps its body and `Content-Type`. The body must be whole: when it is
  sent in pieces, the plain answer is sent.
- Socket and topic refusals, 502, 503 and 504 keep their plain answers.

Refused forms, with a hint to the right one: `ControllerAdvice`,
`RestControllerAdvice`, `ExceptionHandler`, `ExceptionFilter` and
`UseFilters`; `@HandlesError("Name")` with a text argument; a missing,
`any`/`Object` or non-error parameter type; a static method; more than two
parameters; a route annotation on a handler method.

## Validation and current limits

- Each managed type must have the required role suffix, the exact file name
  and the shared realm folder. Controllers live in `server/controllers/`.
- Discovery orders definition dependencies deterministically. All tokens
  resolve in that captured entry scope of the same language.
- Included modules do not resolve relative imports recursively. Ordinary
  imports in entry points keep their supported language behavior.
- Managed types are top-level, in the default package/namespace. KYCKR does
  not support any of these: nested managed classes, registration inheritance,
  named DI (dependency injection) namespaces, interface tokens, lazy proxies,
  factories or global scanning. Routing parameter annotations do not select providers.
- Limits per invocation:

  | Limit | Value |
  | --- | --- |
  | Providers | 128 |
  | Dependencies per provider | 32 |
  | Verbs | seven |
  | Assembled source | 1 MiB |
  | Planned constructions | 4,096 |
  | Identifier length | 128 bytes, ASCII only |

- Invalid graphs and inferred dependencies report YC2015. An invalid role
  layout reports YC1310. The compiler does not call providers to infer
  dependencies.
- Handler and generated server-prefixed names are reserved in annotated units.
  Do not mix a plain Handler and an annotated controller in the same unit.
- KYCKR does not add guards, interceptors, filters or implicit module
  visibility.

Unmanaged behavior types keep their explicit construction contract, including
`Behaviors.construct(Type, values)`. Browser Client graphs use generated
owner construction. Native client page construction and explicit context disposal
do not change. KYCKR adds no global client dependency container.

See [project structure](BEHAVIOR_PROJECT_STRUCTURE.md),
[shared behavior APIs](BEHAVIOR_ANNOTATIONS.md),
[ADR 0031](adr/0031-realms-mirror-each-other.md),
[ADR 0021](adr/0021-yon-annotation-frontend.md),
[ADR 0024](adr/0024-strict-annotation-modules.md),
[ADR 0025](adr/0025-required-constructor-inference.md) and
[ADR 0027](adr/0027-scoped-discovery-and-managed-resources.md).
