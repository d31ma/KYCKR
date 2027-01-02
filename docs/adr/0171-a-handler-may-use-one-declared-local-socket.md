# ADR 0171: A Handler May Use One Declared Local Socket

- Status: Accepted. The declaration and the forwarding are built.
- Date: 2027-01-01
- Amends: [ADR 0113](0113-the-operating-system-confines-handler-egress.md)
  (local services reached through Unix sockets)
- Requested by: KYCKR-241

## Context

The operating system refuses every Unix socket to a handler (ADR 0113). This
is right for sockets that nobody named, such as the socket of a container
service. But an application may need one local service on the same computer
that listens only on a Unix socket, because a socket file has an owner and a
network port has none.

Two ways around this exist, and both are worse. `egress.enforcement` set to
`proxy` removes the confinement for every handler. A network port for the
local service opens it to every user of the computer.

## Decision

### The declaration

1. **The application names the socket in `server/application.json`:**

   ```json
   {
     "outgoing": {
       "sockets": {
         "engine": { "path": "/run/engine/engine.sock" }
       }
     }
   }
   ```

   - There is at most one entry. The form is a named map, like
     `outgoing.runtime`, so a later version can allow more entries without a
     new form.
   - The name has 1 to 32 lowercase letters and digits.
   - `path` is the only member, and it is required. It is an absolute path of
     at most 103 bytes, the limit of macOS (Linux allows 107). It has no
     empty part, no `.` or `..` part and no control character.
   - No environment variable sets it. A `${NAME}` placeholder in the file
     works as for every other setting.
2. **The server checks the declaration when it starts.** A wrong declaration
   stops the start with `KY2244`. `kyckr handler invoke`, `kyckr test` and the
   doctor command read the same settings and refuse it too. The message names
   the rule and not the path.
3. **The server checks the file when it exists.** It must be a socket, not a
   link to one, and its owner must be the user that runs the server. A file
   that does not exist is accepted, because the local service may start
   later.
4. **The handler sees a name, never a path.** In `APPLICATION_JSON` and
   `KYCKR_APPLICATION_JSON` the entry is `{"engine": {}}`. The path is not a
   secret: a handler can read the project's files. Hiding it keeps handler
   code from depending on it.
5. **Everything else stays refused.**
   - A name that is not declared is refused with `KY2245`.
   - A handler that opens a socket itself is refused by the operating system,
     also when it opens the declared path. The Seatbelt profile, the Landlock
     rules and the seccomp filter do not change.
   - A declaration with `handlers.isolation.mode` set to `firecracker` stops
     the start with `KY2244`: such a handler has no way to the server's
     resource endpoint.
   - macOS and Linux only. On Windows a declaration stops the start with
     `KY2244`. Windows is a later decision, because its socket files have
     other ownership rules.

### How a request is forwarded

6. **The server opens the socket, not the handler.** The handler calls the
   resource endpoint that it already has, with its invocation token, and
   gives the declared name and one request line. The server finds the name
   with `LocalSockets::find`. No new port and no new token exist.
7. **One call is one connection, one line out and one line back.**
   - The request is UTF-8 text with no line break. The server adds the line
     feed, writes the line, and reads up to the first line feed.
   - Each line has at most 1 MiB with its line feed, the limit of the resource
     endpoint. The JSON command and the JSON answer have the same limit, so a
     line with many quotes must be shorter. The endpoint refuses a longer
     command as it refuses every other long command.
   - The server then closes the connection. It ignores bytes after the first
     line feed. It never sends a request twice, because it cannot know
     whether the service already did the work.
   - The time limit is what is left of the handler call, less the grace time
     that the server keeps to end the handler. So the handler still gets the
     answer that the time is over.
8. **The server checks again at each call.** It repeats the file check of
   point 3. After it connects and before it writes, it asks the operating
   system for the user of the other side, and closes the connection when
   that is another user. This closes the gap between the check and the
   connection. The connection is a stream connection, so a datagram socket
   fails here; the file alone does not show the kind.
9. **A failure is an answer to the handler, not a stop of the server.** The
   handler learns one of: the name is not declared, the service does not
   answer, the line is too long, or the time is over. The log has the name
   and the reason, never the path or the line.
10. **The command is `localSocket`.** It has the members `name` and `line`. The
   answer is `{"line": "..."}` or `{"refused": "..."}` with `undeclared`,
   `unanswered`, `tooLong` or `timedOut`. Handlers send it with the `command`
   method of `DataSource`, which every server language with managed storage
   has, so no prelude gets a new name.

## Consequences

- An application can use one local service, and its handlers stay confined.
- The local service must speak one line per request and one line per answer.
  Streams and open connections are not supported.
- Every handler of the application may use the declared name. A limit per
  route is not decided here.
- The local service sees the server's user and process, not the handler's. It
  cannot tell two handlers apart.

## Limits

- The user that runs the server owns the socket, so another program of the
  same user can replace it. The checks protect against other users only.
- The owner check follows links in the folders above the socket. macOS has
  such links in normal paths (`/tmp` and `/var`).
