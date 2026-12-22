# ADR 0153: An S3-Style API Lives Under a Prefix Now, and on a Second Listener Later

- Status: Accepted for decision 0; Proposed for decisions 1 to 4
- Date: 2026-12-21
- Requested by: the President, 2026-12-21 (item 3 of the back-end brief, KY-LISTEN1)

## Context

An application wants an object storage API in the S3 form (AWS SigV4,
path-style buckets) beside its web page. Path-style means the first path
segment is the bucket: `GET /{bucket}/{key}`. Today `kyckr` binds one
port (`yon.server.host` and `yon.server.port`). The page server of KWYCKR
and KYCKR share that one origin: the page owns every path that no route
claims, and Yon routes own the paths they declare. A bucket named like a
page path (`/about`, `/assets`) would clash.

`yon.server` is a closed set checked by the shared YCKR crate
(`yckr-source`, `application/shape.rs`): any new member there stops the
start. The public front door is the KWYCKR page server
(`kwyckr/src/page_server/host_guard.rs`): it runs the `Host` check
(`server.hosts`), CORS (`server.origins`) and the security headers, then
forwards Yon calls to the private `kyckr` backend, which accepts only
calls that carry the backend secret header (`BackendGuard`).

Proof that a second port is missing: `kyckr` binds one `ServerListener`
(`crates/kyckr/src/server.rs`), and `yon.server` refuses any listener
member. The real-server tests for a group listener are kept outside the
tree for the slice that builds it.

Proof with the real `aws` command (aws-cli 2.39.4, botocore): with
`--endpoint-url http://127.0.0.1:P/s3` it sends `GET /s3/demo/photos/a.bin`
and `GET /s3/demo?list-type=2&encoding-type=url`. It keeps the endpoint
path, and the `Host` header is always the endpoint host.

## Options

| | (a) Second listener | (b-host) Host route `s3.<host>` | (b-prefix) Reserved prefix |
| --- | --- | --- | --- |
| Path space for the API | Whole space, as S3 clients expect | Whole space, but only for that host name | Only under the prefix |
| Works with `aws --endpoint-url` | Yes | No for local use: the client sends `Host: 127.0.0.1`, so a host route needs DNS or `/etc/hosts` | Yes: the CLI keeps the endpoint path (tested) |
| Clients that refuse an endpoint with a path | Work | Work with DNS | Do not work (not tested here) |
| Needs KYCKR work | Yes: a public front door in kyckr (below) | Yes, and in KWYCKR | None: routes with `{key...}` exist today |
| TLS | One certificate per listener, or none behind a proxy | Needs a name or wildcard certificate for the extra host | Unchanged |
| Host list | Its own `hosts` per listener | Becomes the route key: mixes routing and the `Host` check | Shared |
| Origin check and CORS | Own rule per listener; an API listener for non-browser clients sets no `origins` | Must split by host inside one router | Shared with the page: browser rules leak onto the API |
| Page server | Untouched on its port | Untouched, but one port serves two route tables | Must never use the prefix: a rule the page cannot check |
| Config | One new member | A host table | A prefix value |

Why (a) is a large slice: the public front door is the KWYCKR page
server. It runs the `Host` check, CORS, the security headers and the body
limit, and it calls the app's middleware before and after each Yon call
through backend calls (`BackendCall`, `x-yckr-backend-call`). A second
port has no page server in front. So `kyckr` would have to run all of that
itself, and also remove every `x-yckr-*` header and the forwarding
headers from public traffic. If it missed the middleware, a group route
would skip the app's own checks. That front door should be one shared
copy in `yckr-serve` (a YCKR change), not a second copy in KYCKR.

## Decision

0. **Now: a reserved prefix.** An app puts its S3-style controller under a
   prefix that its page never uses, such as `@RequestRoute('/s3/{bucket}')`
   with `@GetRoute('/{key...}')`, and clients use
   `--endpoint-url https://<host>/s3`. This needs no change and is proven
   by `crates/kyckr/tests/it/prefixed_buckets.rs` and the `aws` command.
   The rest of this decision is the planned second listener, for clients
   that refuse an endpoint path; it is built only after the shared front
   door is in `yckr-serve`.

1. **`yon.listeners` is a new top-level member that KYCKR reads.** It sits
   beside `yon.server`, not inside it, so no YCKR change is needed. Each
   member is a named listener:

   ```json
   {
     "listeners": {
       "objects": {
         "port": 9000,
         "controllers": ["ObjectController"],
         "hosts": ["objects.example.test"],
         "origins": []
       }
     }
   }
   ```

   `port` (required, 1 to 65535), `controllers` (required, class names,
   at least one), `hosts` and `origins` (optional, same rules as
   `server.hosts` and `server.origins`). Any other member stops the start
   with `KY2010`. The listener binds `server.host`. No environment
   variable and no alias sets any of it.
2. **The config names the controllers.** A listed controller's routes are
   served only on its listener and are `404` on the main listener; the
   main listener's routes are `404` on a group listener. A controller in
   two lists, a name that is not a controller, and a group listener on the
   main port or on another listener's port stop the start, and the message
   names the member, such as `listeners.mirror.port`. No source marker is
   needed, so the shared YCKR annotation checks stay as they are.
3. **A group listener is public and has its own front door.**
   S3 clients cannot send the backend secret and need no page, so the
   group listener does not go through the KWYCKR page server. `kyckr`
   binds it itself, without the secret guard, and puts in front of it: a
   `Host` check against the listener's `hosts` (localhost names and IP
   addresses always pass; others get `403`), CORS from its `origins`
   (empty means no CORS, the right default for non-browser clients), the
   same security headers and body limit as the page server, then
   identify and middleware as usual. The Origin check of KY-ORIGIN1 reads
   the listener's own `origins` when it lands. The front door also runs
   the app's middleware before and after each call and removes every
   `x-yckr-*` and forwarding header. It comes from the shared
   `yckr-serve` crate, moved there from the KWYCKR page server, so both
   products run one copy.
4. **Shared state stays shared.** Jobs, topics, workers, the handler
   supervisor and file roots are one set for the whole server. Only the
   route table and the front door differ.

## aws-chunked uploads

The `aws` command and SDKs may send `Content-Encoding: aws-chunked` with
`x-amz-content-sha256: STREAMING-...`: the body is cut into chunks, each
with a signature. This is S3 protocol, not HTTP. KYCKR does not decode it:
the chunk signatures need the app's secret keys and the SigV4 chain,
which are the application's business.

The application decodes it itself. With `@FromBodyFile` the whole body is
stored first, then the controller reads the file and writes the decoded
object. The cost is one extra copy on disk (the stored body is the object
plus about 90 bytes per chunk, so about the object size) and one extra
read; memory stays small because the file is read in parts. That is
enough for correctness. A streamed request body reader would save the
copy; it belongs with the streamed body work (KY-STREAM1), not here.
Until then, clients that can should set
`AWS_REQUEST_CHECKSUM_CALCULATION=when_required`.

## Consequences

- Today an app serves its page and an S3-style API on one port, the API
  under a prefix, with the page's host and origin rules.
- Later, an app can serve the API on a second port with its own rules.
- Two ports mean two firewall and proxy entries for the operator.
- A later `server.listeners` inside the closed set would need YCKR; this
  ADR keeps it outside on purpose.
