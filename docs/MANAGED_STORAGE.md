# Managed server Storage

The server can initialize one datasource and one Redis connection resource. It reads
them from its private startup configuration.

- The client never initializes these resources. The client never receives their credentials.
- If a configured resource cannot connect, the server fails at startup. There
  is no silent in-memory fallback.

## Configuration

Put the non-secret settings in `server/application.json`. The object below is
the `yon` namespace itself:

```json
{
  "datasource": {
    "driver": "postgresql",
    "url": "postgresql://db.example.com:5432/catalog",
    "username": "${DATABASE_USERNAME}",
    "password": "${DATABASE_PASSWORD}"
  },
  "redis": {
    "url": "rediss://cache.example.com:6379/0",
    "username": "${REDIS_USERNAME}",
    "password": "${REDIS_PASSWORD}"
  }
}
```

Put the secrets in the `.env` file at the project root. Replace the example
values. Never commit this file.

```dotenv
DATABASE_USERNAME=replace-me
DATABASE_PASSWORD=replace-me
REDIS_USERNAME=replace-me
REDIS_PASSWORD=replace-me
```

Credentials:

- You must supply network SQL usernames and passwords explicitly.
- Passwords belong in the root `.env` or in the environment of `kyckr`. The
  properties name them with `${NAME}` placeholders.
- KYCKR rejects driver-specific ambient PostgreSQL configuration. It does not
  read settings from `PG*` variables or from `.pgpass`.

TLS (Transport Layer Security):

- The optional setting `yon.datasource.tls.ca` names an absolute path to a CA
  (certificate authority) certificate. Use it for a private PKI (public key
  infrastructure).
- This setting never turns off identity verification.
- PostgreSQL, MySQL, MariaDB and Redis use bundled WebPKI roots for TLS.
- SQL Server uses the native TLS backend (OpenSSL on Linux, Security.framework
  on macOS, SChannel on Windows).
- A private SQL CA adds trust. It does not skip certificate checks or hostname
  checks.

| Driver | Non-secret URL | Raw SQL parameters |
|---|---|---|
| `postgresql` | `postgresql://host:5432/catalog` | `$1`, `$2` |
| `mysql` | `mysql://host:3306/catalog` | `?`, `?` |
| `mariadb` | `mysql://host:3306/catalog` | `?`, `?` |
| `sqlite` | `sqlite::memory:` or `sqlite:///absolute/existing.db` | `?`, `?` |
| `sqlserver` | `sqlserver://host:1433/catalog` | `@P1`, `@P2` |
| `byckr` | `/absolute/root` | `$1`, `$2` |

- SQLite files must already exist. The configuration does not create them.
- In-memory SQLite belongs to this server. Its data is lost on restart.
- For production schema changes, use explicit migrations outside request
  handlers.
- The URL must not contain credentials, fragments or arbitrary URL options.

## BYCKR

`fylo` is a document store. It is not a SQL server (ADR 0032; ADR means
architecture decision record).

Configuration rules:

- The URL is `/absolute/root`. On Windows, write the drive after the
  third slash with forward slashes, as in `/C:/data/catalog`.
- The root directory must already exist.
- The path must be spelled canonically. BYCKR refuses a path that goes through a
  symlink or that uses different letter case.
- BYCKR accepts no credentials and no TLS keys. Its one other setting is
  `timeout`: the store deadline in milliseconds, a whole number from 1000
  to 60000 (default 5000). The store calls of one handler answer share it;
  the first page of a scroll keeps its 30 seconds. (Keys in
  `application.json` hold only lowercase letters and digits.)

How the server runs BYCKR:

- The server finds the `fylo` binary on `PATH`, in the same way it finds
  language toolchains.
- The server owns one long-lived `fylo exec --loop` subprocess for its whole
  lifetime.
- The server and the subprocess speak the bounded NDJSON (newline-delimited
  JSON) machine protocol. The subprocess closes when the server closes.
- The startup, admission and operation deadlines are the managed storage
  bounds listed below.
- When a project configures the driver, `yckr doctor` reports the requirement
  `fylo datasource`.
- One BYCKR process owns a root at a time. It takes the root on its first
  request after the handshake and keeps it until it exits. When another
  process holds the root, BYCKR answers `EROOTLOCKED`. KYCKR then treats the
  root as busy: it waits and sends the same request again, first after 10 ms,
  then after twice as long each time, at most 200 ms, for at most 2 seconds
  in all (ADR 0128). If the root is still busy after 2 seconds, the call fails
  as before, with `KY2160` `FYLO operation failed (EROOTLOCKED).` These
  limits are fixed; no setting changes them. Every other BYCKR error fails at
  once.
- When a store call passes its deadline, the server stops its BYCKR process
  and fails the call with `KY2160` `Managed storage operation deadline
  exceeded during FYLO putData; ...` (naming the real operation, also for a
  call that only waited behind the stuck one). It stops the process gently:
  it closes the process's input at once, so `fylo exec --loop` can finish
  the request in progress and exit by itself, and it sends a kill only when
  the process has not exited 1 second after that (ADR 0128, amendment 4).
  The next call waits until that process has exited before it starts a new
  one. When it has exited, the server writes
  `{"event":"storage.fylo_process_stopped","exit_ms":N,"operation":"putData","stop":"closed","wait_ms":M}`
  to its standard error: `exit_ms` is the time from closing the input until
  KYCKR saw the exit, which happens only when the next store call (or the
  stop of `kyckr`) needs the process, so it can be much longer than BYCKR took to
  exit; `wait_ms` is how long that call waited for the exit; and `stop` is
  `closed` when the process exited by itself or `killed` when it had to be
  killed.
- A handler's store client waits for the server's answer until the
  invocation's own deadline plus 1 second; there is no fixed 5-second
  client limit any more, in any language (ADR 0128, amendment 4). A store
  call that ends without an answer to the handler (it gave up, or the
  invocation ended) still writes its line, with `"result":"cancelled"`.
- A BYCKR request is sent only when at least 100 ms of the store deadline is
  left (for a start-up request, counting the start-up allowance). With less,
  the call fails at once with `KY2160` `Managed storage operation deadline
  exceeded before the FYLO request was sent; nothing was written.` and the
  BYCKR process keeps running, because it never got the request.
- When `kyckr` stops (SIGTERM or SIGINT on Linux and macOS; Ctrl-C,
  Ctrl-Break, closing the console window, logoff or shutdown on Windows),
  it first lets running requests finish (10 seconds). Then it closes the input of
  its BYCKR process at once, even while a store call still runs, waits about
  2 seconds in all for the exit (after a store-call deadline it waits
  1 second), kills it only if it is still running, and writes
  `storage.fylo_process_stopped` with `"operation":"shutdown"` and `stop`.
  A BYCKR process that is stuck cannot hold up the stop for more than about
  2 seconds, inside the 3 seconds that `kyckr` gives its resources to close.
  On Linux a `killed` line also names BYCKR's process state at the kill
  (`"state":"D"` means it was stuck in a disk wait, where even a kill waits
  for the disk); elsewhere `state` is null. A platform that kills `kyckr` a fixed time after SIGTERM
  (`docker stop` waits 10 seconds by default) needs a longer wait, such as
  `docker stop --time 15`, so this step runs first.
  Known limits: Windows ends a process about 5 seconds after a console
  close, logoff or shutdown event, whatever it is doing, so with a request
  still running the BYCKR step may not be reached. Windows
  delivers logoff and shutdown events only to console processes that load
  no window libraries, and a hard end (`TerminateProcess`, Task Manager's
  End task, `taskkill /F`, SIGKILL) reaches no handler at all. In those
  cases BYCKR sees its input close when `kyckr` ends, so it still finishes the
  request it is running and exits by itself.
- BYCKR's own error output is kept in memory: the last 20 lines or 4 KiB,
  whichever is smaller, each line cut at 512 bytes, read on its own task so
  BYCKR never waits for it. Only when a BYCKR process ends badly (it had to be
  killed, or it exited with an error or by a crash, which includes a broken
  pipe) the server writes it as one line next to
  `storage.fylo_process_stopped`:
  `{"event":"storage.fylo_stderr","lines":["..."],"operation":"putData"}`.
  The root path in it is replaced with `<root>`. It never reaches a handler
  answer or a `handler.storage_failed` line. A BYCKR process that stops
  cleanly writes nothing.
- Start-up does not use up the deadline. BYCKR may repair a root when it
  starts, and a collection on its first write after a process was stopped
  in the middle of a write. So after every start of a BYCKR process (the
  first one and each new one after a stop), the first request for each
  collection or queue topic is a start-up request. The time a start-up
  request takes does not count against the deadline of the call or of the
  handler answer, up to `startup` milliseconds of extra time per handler
  answer in all (default 20000, 1000 to 120000). A busy root
  (`EROOTLOCKED`) answers at once, so the wait for a busy root still counts
  (ADR 0128, amendment 4). A call of another handler answer that waits for
  the BYCKR process while a start-up request runs keeps its time too: its
  deadline moves by the start-up time it waited behind, from its own
  answer's allowance. Waiting behind any other slow call still counts. Keep `timeout` plus `startup` below the request
  limit of the platform that runs `kyckr`, such as the timeout of a Lambda
  function or of the proxy in front of it; otherwise the platform ends the
  request first.
- So two servers, or two serverless containers of one function, must not
  share one BYCKR root for long: the second one waits up to 2 seconds per
  request and then fails. Give each root one owner.

```json
{
  "datasource": {
    "driver": "byckr",
    "url": "/srv/catalog"
  }
}
```

KYCKR maps repository commands to document operations. Because of this, a
repository written for a SQL datasource works without changes:

| Repository operation | BYCKR |
| --- | --- |
| `save` without an identifier | `putData`; returns the entity carrying its assigned TTID |
| `save` with an identifier | `patchDoc`, then the stored document |
| `delete` | `delDoc`; a missing document is `false`, not an error |
| `find` and derived queries | `findDocs` with `$ops` predicates |
| `count`, `exists` | `findDocs`, counting matches |

Identifiers:

- BYCKR assigns identifiers. Applications do not.
- A `save` that names an identifier that BYCKR does not know fails with
  `FYLO assigns identifiers; save a new entity without one.`
- The id field of an entity holds the TTID.

Queries:

- `$ops` is an OR of AND-objects.
- `eq`, `ne`, `lt`, `lte`, `gt`, `gte`, `isNull` and `isNotNull` become
  `$eq`/`$ne`/`$lt`/`$lte`/`$gt`/`$gte` predicates.
- `in` creates one predicate for each value.
- BYCKR has no `ORDER BY`. The server applies ordering and paging itself, over
  the bounded set of matches. That set holds at most 10,000 documents.
- If the offset and size of a page reach past that bound, the server refuses
  the page. It does not silently cut the results short.
- Count and exists queries cannot order or paginate.

Collection names:

- A collection name has 2 to 64 lowercase letters, digits and hyphens. It
  starts and ends with a letter or a digit. This is BYCKR's own grammar, so
  `hd-events` works.
- KYCKR refuses `..`, `/`, `\`, `_`, upper case and the BYCKR reserved words
  (`sql`, `as`, `then`, `db`, `engine`, `cache`, `queue`, `startup`, `join`,
  `ready`, `close`) before it calls BYCKR (`KY2160`). Store tables follow the
  same rule.

Documents, collections and the queue (BYCKR only; the SQL drivers refuse these
commands with `KY2160`). Every server language with a DataSource has the methods
below; Python, Ruby and Rust write them in snake case, C# and Go in Pascal case:

| DataSource method | BYCKR | Answer |
| --- | --- | --- |
| `findById(collection, id)` | `getLatest` | The newest version, or null. |
| `insert(collection, document)` | `putData` | The document with its TTID; a document that has an id is refused. Go answers the id. |
| `patch(collection, id, fields)` | `patchDoc` + `getDoc` in one step | The patched document, or null. |
| `deleteById(collection, id)` | `delDoc` | `true`, or `false` when it was gone. |
| `scroll(collection, where, cursor, size)` | one `findDocs`, then pages | `{content, nextCursor}`. |
| `createCollection(name)` | `createCollection` | `true`; it already existing is fine. |
| `dropCollection(name)` | `dropCollection` | `true`, or `false` when there was none. |
| `collectionExists(name)` | `findDocs` with `$limit` 1 | `true` or `false`; reads at most one document. |
| `publish(topic, payload, key)` | `queuePublish` | The message id; the same key and payload answer the first id. |
| `claim(topic, group, maxMessages, leaseMs)` | `queueClaim` | Up to 100 deliveries `{id, receipt, attempt, payload}`. |
| `ack(topic, group, delivery)` | `queueAck` | `true`. |
| `nack(topic, group, delivery, delayMs)` | `queueNack` | `true`. |

Patch:

- `patch` sets only the named top-level fields, like `Update.set` in Spring
  Data MongoDB. Other fields stay. A null value stores null. A nested object
  replaces the old one. The id cannot change.
- The server holds the BYCKR subprocess for the change and the read of the
  result. Patches that run at the same time are applied one after another, so
  none loses another's fields.

Scroll:

- One page has 1 to 100 documents (20 by default) in id order, which is the
  order BYCKR created them in. `where` is null or an object of field values
  that must all be equal.
- There is no offset and no 10,000 limit. The first page reads every match
  once and keeps the documents in the server for 15 minutes under a random
  cursor (at most 8 open scrolls). Later pages read from that snapshot, so
  inserts and changes do not move documents between pages, and reading the
  same cursor again reads the same page.
- BYCKR 26.33 runs its whole query again for every continuation page of its
  own pagination, and `getDoc` reloads the collection index. That is why the
  server keeps the snapshot itself.
- The first page may take up to 30 seconds (the scroll deadline, also in the
  language clients). The matches of one scroll must fit in BYCKR's 8 MiB
  response frame. An expired cursor, a cursor from another query and a server
  restart are refused; start again from the first page.

Queue:

- This is BYCKR's own durable queue. KYCKR adds no queue of its own and no
  broker. Delivery is at least once: a delivery that is not acknowledged
  before its lease ends is claimed again. Handlers must be safe to run twice.
- `claim` takes a lease of 1 ms to 24 hours (30 seconds by default) and gives
  up after 3 attempts by default; BYCKR then keeps a dead letter per group.
  Acknowledging again with the same receipt is fine; a stale receipt is
  refused.
- Topic and group names have 1 to 127 ASCII letters, digits, dots, hyphens
  and underscores, and start with a letter or a digit.
- Statistics, lease extension and dead-letter reads stay with the `fylo`
  tools for now.

Raw SQL:

- Raw `dataSource.query(sql, parameters)` uses the SQL subset of BYCKR.
- The server replaces each `$1`, `$2` parameter with an escaped literal before
  it calls `executeSQL`.
- The server runs one statement at a time.
- The result is keyed by id. The server returns it as rows that carry the `id`
  field.
- The BYCKR subset has no aggregate functions. Do aggregation in the
  application or with a derived count.

## DataSource injection

Declare a RequestRoute controller in `server/controllers/CatalogController.ts`.
Put the service below in the shared file of the realm,
`server/services/CatalogService.ts` (ADR 0031):

```typescript
@Service
@NeedsAll
class CatalogService {
  dataSource: DataSource;

  findByName(name: string) {
    return this.dataSource.query(
      'SELECT id, name FROM products WHERE name = $1', [name]
    );
  }
}
```

- This service is a managed provider, like a Spring service that asks for a
  `JdbcTemplate`. The example method contains explicit parameterized SQL.
- A Store cannot hold this code: a Store is a contract that names its Entity,
  and KYCKR writes each of its queries (`YC1308`). It takes `fields`,
  pagination options and an optional `setup`, and provides derived query
  methods.
- The entity adapter of a Store can pass the generated command object to
  `dataSource.command(command)`. The entity authorization checks still apply.
- Do not interpolate values into SQL strings.
- The same service runs against the `byckr` driver, except for the raw SQL
  features that BYCKR does not have.

Redis:

- `NeedsAll` also injects a `Redis` field (`redis` in
  JavaScript).
- Its API is `get(key)`, `set(key, value, ttlSeconds)` and `delete(key)`.
- Values are JSON. Every write requires an expiry. Keys and values have size
  limits.
- C# also offers the usual PascalCase names as method aliases.
- Rust methods return `Result<Json, YonResourceError>`. Handlers may return
  that result directly.

## Bounds and failure behavior

- Startup: 10 seconds. Storage operations: 5 seconds (a BYCKR datasource can
  set 1 to 60 seconds with `timeout`). At most 16 admitted
  operations.
- One store-time budget per answer: all store calls of one handler run that
  answers once (an HTTP route, `yckr --k handler invoke`, a worker run) share one
  budget of `timeout` (default 5 seconds). Only the time while at least one
  of its store calls runs counts, waits included; calls that run at the same
  time count once. Time outside store calls, such as outbound HTTP or the
  handler's own work, does not count. A call that stalls uses up the budget,
  and every later store call of that answer fails at once with the deadline
  error ("... the store-time budget is spent ..."), so one stall fails the
  answer after about one `timeout`. Start-up time is given back up to
  `startup` (see BYCKR above). Streams, sockets and `yckr --kw --k test` units give each
  store call its own deadline, and the first page of a scroll keeps its 30
  seconds (ADR 0128, amendments 2 to 4).
- SQL pools: at most 8 connections (1 for in-memory SQLite). TDS (Tabular Data
  Stream, the SQL Server protocol) is serialized.
- BYCKR: one subprocess, 1 MiB requests, 8 MiB responses. Each Store query
  scans, orders or pages at most 10,000 matching documents; `scroll` has no
  count limit, a 30-second first page and an 8 MiB snapshot. A cancelled or
  timed-out BYCKR call stops the subprocess, so a late answer can never be
  read as the answer to the next call. The next call first waits until the
  stopped process has exited, and only then starts a new one (ADR 0128
  amendment). That wait (the grace, a kill, and a disk read the kill must
  wait for) counts as start-up time: it shows in `wait_ms` and `startup_ms`,
  and it may use the start-up allowance (`startup`), so a call still fails
  with `KY2160` at that cap instead of waiting forever. A process stuck in a slow disk write still
  holds the root until it exits; starting a second one earlier made every
  call fail with `EROOTLOCKED`.
- Results: at most 100 rows, 64 columns per row and 1 MiB of serialized JSON.
- SQL values: null, finite numbers, booleans and strings.
  - Date, decimal and JSON types that are specific to one database need
    explicit SQL casts.
  - Return wide integer IDs as text when browser JSON numbers are not precise
    enough.
- Raw queries accept one data statement or schema statement.
  - KYCKR rejects session commands, transaction commands and batches
    separated by semicolons.
  - Use parameters even for text that contains semicolons.
  - Raw nullable parameters may need typed casts that are specific to the
    driver.
- KYCKR discards a connection after it runs raw network SQL. Because of
  this, arbitrary session state cannot leak into another request.
- Public resource errors do not include SQL errors, credentials, query text or
  capability tokens. Check diagnostics on the database side with authorized
  operational access. Do not log credentials or query parameter values.
- When a storage command of a server handler fails, the supervisor writes one
  JSON line to the standard error of `kyckr`, next to `http.access` and
  `handler.log` (ADR 0128):
  `{"diagnostics":[{"code":"KY2160","message":"FYLO operation failed (EROOTLOCKED)."}],"event":"handler.storage_failed","request_id":"..."}`.
  It holds only the diagnostic code and KYCKR's own fixed message, which
  for BYCKR names BYCKR's error code. It never holds the command, stored data,
  SQL text, BYCKR's own message (which names the root path) or the capability
  token. The handler's answer does not change: it still sees only
  `Yon managed resource operation failed.`
- When a storage command of a server handler takes 1 second or more, the
  supervisor also writes one `handler.storage_slow` line (ADR 0128,
  amendment 4):
  `{"call_ms":40,"collection":null,"datasource":"byckr","event":"handler.storage_slow","operation":"document.insert","request_id":"...","result":"ok","startup_ms":7100,"wait_ms":7200}`.
  - `wait_ms` is the time the call waited: for the BYCKR process lock, for an
    old BYCKR process to exit, for a busy root (`EROOTLOCKED`), and for
    start-up requests. `startup_ms` is the part of `wait_ms` spent in
    start-up requests. `call_ms` is the rest of the call.
  - `operation` is one fixed name, such as `save`, `query.find`,
    `sql.rows`, `document.insert`, `queue.claim` or `redis.get`, or
    `unknown`. `collection` is the table of a repository command, which
    comes from the application's model, when it is a plain name (letters,
    digits, `-`, `_`, `.`). It is `null` for document, queue and SQL
    commands, whose collection or topic names handler code passes at run
    time. `datasource` is the driver, or `redis`. `result` is `ok` or the
    diagnostic code, such as `KY2160`.
  - The line never holds stored data, SQL text, Redis keys or the token.
  - `datasource.slowcall` sets the threshold in milliseconds (1 to 60000,
    default 1000). `datasource.logcalls: true` also writes a
    `handler.storage_call` line, with the same fields, for every other store
    call; use it only while you debug. Both apply to every driver and to
    Redis commands; the drivers themselves never see these two keys.
- `KYCKR_RESOURCE_ENDPOINT` and `KYCKR_RESOURCE_TOKEN` are private outputs of the
  supervisor for one invocation. They are not application settings.
  - Do not write them in `.env`.
  - Do not expose them through an endpoint.
  - Do not copy them into a client bundle.
  - The supervisor replaces inherited values. It revokes access when the
    invocation ends.
- There is no automatic retry, no transaction annotation and no rollback for
  the whole request. The one exception is a busy BYCKR root (`EROOTLOCKED`),
  which BYCKR refuses before it runs the request, so sending it again is safe.
  A cancellation does not prove that a mutation did not commit.

Before you claim support or release readiness, check the qualification
evidence below and the language runtime results in
[`SUPPORT_TIERS.md`](SUPPORT_TIERS.md).

## Qualification evidence

SQL and Redis:

- On 2026-09-15, real SQLite repository injection passed across all eight server
  language adapters.
- Separate driver contracts passed against PostgreSQL 18, MySQL 8.4 and
  MariaDB 11.8, with verified TLS and a generated fixture CA. They also passed
  against Redis 8.
- Run `node scripts/test-managed-storage.mjs` to repeat the isolated Docker
  matrix. CI runs this same fixture harness. It does not change application
  databases.
- `node scripts/test-managed-storage.mjs --without-docker` runs the SQLite and
  BYCKR contracts, and the Redis contract against a local `redis-server` when
  one is on `PATH`, or else against `garnet-server`. CI runs it on macOS
  (Redis from Homebrew) and on Windows, where Redis ships no build, so the
  Windows job installs Garnet 2.2.4 and runs the Redis contract against it.
  On Windows the BYCKR contract also runs the server route phase: the shared
  supervised runner reads Windows processes through CIM (WG1).
- On 2026-10-24 that Windows job passed on `windows-latest` (x64, develop
  `34409d70`, run 40098937901 (old repository, removed)):
  25 storage unit tests, the BYCKR route phase ("server autowired resources and
  raw SQL") against BYCKR v26.33.02, and
  `storage::tests::redis_real_json_ttl_and_delete` against Garnet 2.2.4.
- On 2026-10-25 the same harness passed on Windows 11 ARM64 (the Surface,
  commit `661753db`, WG2), with the x64 BYCKR running under emulation and
  Garnet 2.2.4 on .NET 10.

BYCKR:

- On 2026-09-15, the BYCKR driver passed its storage unit contract. It also
  passed a server route against a real `fylo` binary. The route tested save,
  patch, find, count, exists, `in` predicates, raw SQL and delete.
- `yckr doctor` reported the `fylo` requirement for a project that configures
  the driver.
- On 2026-10-04, the document, collection, scroll and queue commands passed
  their storage unit tests (including 12 concurrent patches and a scroll over
  10,050 documents) and ran through real `yckr --k handler invoke` Go (typed models)
  and Python services. The website example ran the same flow in every server
  language that has a DataSource against a real `fylo` binary.
- On Windows, BYCKR v26.33.02 starts `powershell.exe` on every write to read
  its own start time for the collection lock, so each write takes about
  0.8 s (FY1, 2026-10-29, measured on the Surface ARM64 with the x64 BYCKR).
  The `fylo_datasource` CLI tests do 123 writes in one request: about 97 s
  of BYCKR time, against 6 ms a write natively on macOS (0.85 s in all) and
  10 ms under Rosetta (1.3 s), so emulation is not the cause. With
  PowerShell answered instantly the same writes took 7.7 s. In a full
  Windows test run those PowerShell starts also slowed the tests running
  beside them. The tests now seed 12 documents and scroll them 5 at a time
  (still 3 pages), about 19 writes, and Windows keeps a 240 s handler
  deadline. CI's Windows native job installs no BYCKR, so the tests skip
  there.
- On 2026-11-10 the pin moved to BYCKR v26.45.07, which has BYCKR commit
  `d75e4ba` and finds the identity once per process. In `windows-vm`
  (Windows 11 ARM64, the x64 BYCKR), one `fylo exec --loop` process, the way
  KYCKR runs BYCKR, took 1.9 s for its first write and 3.6 ms on average
  for the next 19. A new process for each write still takes about 0.9 s,
  so keep one process open. The local Mac, Linux and Windows lanes and
  `scripts/test-managed-storage.mjs --without-docker` passed on this pin.

Which drivers a build has:

- SQLite and BYCKR are always built in. The network drivers are cargo
  features: `storage-postgres`, `storage-mysql` (MySQL and MariaDB),
  `storage-redis` and `storage-sqlserver`. `storage-all` turns on all four.
  Release builds use the `shipped` feature set of `kyckr-cli`, which turns
  on `storage-all`; a default `cargo build` has none of them.
- A `kyckr` built without a driver refuses a datasource or Redis setting that
  needs it at startup with `KY2160`, and the message names the feature.
- Without the network drivers, `kyckr` links no rustls, ring, sqlx network
  driver, Redis client, TDS driver or native TLS stack. Without
  `storage-sqlserver`, a Linux build needs no OpenSSL headers and does not
  load `libssl`.
- `scripts/test-managed-storage.mjs` builds with `storage-all`. A binary
  passed through `KYCKR_STORAGE_TEST_BINARY` or `KYCKR_BIN` must be built with
  it too.

Redis client:

- KYCKR speaks to Redis with its own small client (RD3), not the `redis`
  crate. It sends only the commands the server offers: `GETRANGE`, `SET … EX` and
  `DEL`, plus `AUTH` (only when a password is set, with the username when
  there is one) and `SELECT` (only for a database other than 0) when it
  connects. It uses RESP2.
- `rediss://` uses TLS through rustls with the bundled WebPKI roots and
  checks the certificate and host name. It never falls back to plain text.
  There is no option to skip verification.
- `kyckr` connects when it starts managed storage, and a Redis it cannot reach
  then stops startup. Each attempt has 1 second for TCP, TLS, `AUTH` and
  `SELECT`. After a failure it retries 6 times, waiting 100 ms, doubling
  each time, plus random jitter.
- Commands share one connection. Each reply must arrive within 500 ms, or
  the command fails. A reply that does not fit the protocol, or is larger
  than the value limit allows, closes the connection.
- When the connection drops, the command that was waiting fails and is not
  retried. The next command reconnects, with the same backoff.
- `storage::redis_store::tests` checks this against an in-process RESP2
  server on every platform. On 2026-10-30 the ignored
  `storage::tests::redis_real_json_ttl_and_delete` contract passed against
  Redis 8.10.3 (databases 0 and 3). A self-signed TLS Redis was refused
  (`certificate unknown`).

SQL Server:

- On 2026-10-19, the ignored
  `storage::tests::sql_real_repository_nullable_columns` contract passed
  through the TDS adapter against SQL Server 2022 (the digest-pinned
  `mcr.microsoft.com/mssql/server:2022-latest` image) with forced TLS and the
  generated fixture CA. `scripts/test-managed-storage.mjs` starts it with the
  other Docker fixtures, so CI's Linux storage job runs it too.
- On 2026-10-27 (MA10) the same contract passed from macOS, where the TDS
  adapter uses Apple's TLS library (Security.framework), against SQL Server
  2022 in Docker Desktop under Rosetta. It first failed with `KY2160`:
  Apple's TLS library flushes after every TLS record, and the driver sent
  each flush as its own PRELOGIN message, which SQL Server drops. KYCKR
  now sends a handshake flight as one PRELOGIN message on every platform.
  The same day it passed from Windows on ARM64 over SChannel, against that
  container served on the Mac's LAN address.
- `node scripts/test-managed-storage.mjs --serve --drivers=sqlserver` with
  `KYCKR_STORAGE_PUBLISH_ADDRESS=<LAN address>` serves the container to
  another machine, which runs
  `node scripts/test-managed-storage.mjs --remote=<tachyon-storage-fixtures.json>`.
  This is how a host without Docker or without an SQL Server image (Windows
  on ARM64) runs the contract.
- The harness sets `ACCEPT_EULA=Y` for that throwaway container only, which
  accepts the Developer edition license for the test. KYCKR never accepts a
  vendor license for an application database.

Qualification of the whole workspace and of native targets is separate from
these driver checks.
