# ADR 0151: A Second Listener Serves a Named Controller Group

- Status: Proposed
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

Proof that it is missing: `crates/kyckr/tests/it/listener_groups.rs` runs
the real server with a group config. On develop `f7fe8dc41` the group
port has no listener and the group route is answered on the main port.

## Options

| | (a) Second listener | (b-host) Host route `s3.<host>` | (b-prefix) Reserved prefix |
| --- | --- | --- | --- |
| Path space for the API | Whole space, as S3 clients expect | Whole space, but only for that host name | Only under the prefix |
| Works with `aws --endpoint-url http://127.0.0.1:P` | Yes | No: the client sends `Host: 127.0.0.1`, so a host route needs DNS or `/etc/hosts` for local use | No: the CLI puts the bucket right after the endpoint path for path-style; most SDKs drop or mangle an endpoint path |
| TLS | One certificate per listener, or none behind a proxy | Needs a name or wildcard certificate for the extra host | Unchanged |
| Host list | Its own `hosts` per listener | Becomes the route key: mixes routing and the `Host` check | Shared |
| Origin check and CORS | Own rule per listener; an API listener for non-browser clients sets no `origins` | Must split by host inside one router | Shared with the page: browser rules leak onto the API |
| Page server | Untouched on its port | Untouched, but one port serves two route tables | Must never use the prefix: a rule the page cannot check |
| Config | One new member | A host table | A prefix value |

The SDK point decides it. S3 SDKs and the `aws` command build path-style
URLs as `endpoint + "/" + bucket + "/" + key`. Virtual-host style needs
DNS. Only a listener that owns the whole path space works for every
client, in local use and behind a proxy.

## Decision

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
3. **A group listener is public and has its own front door in KYCKR.**
   S3 clients cannot send the backend secret and need no page, so the
   group listener does not go through the KWYCKR page server. `kyckr`
   binds it itself, without the secret guard, and puts in front of it: a
   `Host` check against the listener's `hosts` (localhost names and IP
   addresses always pass; others get `403`), CORS from its `origins`
   (empty means no CORS, the right default for non-browser clients), the
   same security headers and body limit as the page server, then
   identify and middleware as usual. The Origin check of KY-ORIGIN1 reads
   the listener's own `origins` when it lands. This duplicates about 100
   lines of the KWYCKR host guard; moving that guard into the shared
   `yckr-serve` crate, so both products call one copy, is a YCKR change
   for the hub to schedule (not needed for this ADR to work).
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

- An app can serve a page on one port and an S3-style API on another,
  with separate host and origin rules.
- Two ports mean two firewall and proxy entries for the operator.
- A later `server.listeners` inside the closed set would need YCKR; this
  ADR keeps it outside on purpose.
