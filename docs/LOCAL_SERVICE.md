# Calling a Local Service from a Handler

A handler cannot open a socket itself
([ADR 0113](adr/0113-the-operating-system-confines-handler-egress.md)). When a
program on the same computer listens on a Unix socket, the application can
declare that socket by name. The server then sends one line to the program for
the handler and gives back one line
([ADR 0171](adr/0171-a-handler-may-use-one-declared-local-socket.md)).

This works on macOS and Linux.

## Declare the service

Write the name and the path in `server/application.json`:

```json
{
  "outgoing": {
    "sockets": {
      "engine": { "path": "/run/engine/engine.sock" }
    }
  }
}
```

[`APPLICATION_CONFIGURATION.md`](APPLICATION_CONFIGURATION.md) lists the rules
of `outgoing.sockets`.

## Call it

Send the command `localSocket` with the name and one line of text. The line is
often JSON. Do not add a line break: the server adds it.

### TypeScript and JavaScript

```ts
@RequestRoute('/models')
class ModelController {
  @GetRoute
  async list(): Promise<object> {
    const line = JSON.stringify({ question: 'models' })
    const command = { operation: 'localSocket', name: 'engine', line }
    const answer = await new DataSource().command(command)
    if (answer.refused) return { models: [], reason: answer.refused }
    return JSON.parse(answer.line)
  }
}
```

### Go

```go
command := map[string]any{"operation": "localSocket", "name": "engine", "line": line}
answer, err := DataSource{}.Command(command)
```

### Other languages

Every language that has `DataSource` with a `command` method sends the same
command. The application needs no `datasource` setting for it.

## The answer

The answer is an object with one member.

| Answer | Meaning |
| --- | --- |
| `{"line": "..."}` | The reply line of the service, without its line feed. |
| `{"refused": "undeclared"}` | `outgoing.sockets` does not declare the name. |
| `{"refused": "unanswered"}` | The service does not run, is not a stream socket of the user of the server, closed the connection before its line ended, or sent text that is not UTF-8. |
| `{"refused": "tooLong"}` | The reply line is too long. |
| `{"refused": "timedOut"}` | The time of the handler call is over. The service may still have done the work. |

A command without a name or a line, or with a line break in the line, fails as
every wrong resource command does: the call throws or returns an error.

The server writes one `handler.local_socket_failed` line to its standard error
for each refused call. It has the request id, the name and the reason, and never
the path or the text.

## What the service must do

- Listen on a stream socket that belongs to the user of the server.
- Read one line that ends with a line feed, and write one line that ends with a
  line feed. The server closes the connection after the first line and ignores
  the rest.
- Accept one connection for each call. The server never sends a line twice.

## Limits

- The request command and the answer have at most 1 MiB each as JSON. JSON
  writes a quote as two characters, so a line with many quotes must be shorter.
  A command over the limit fails as a wrong command does.
- A handler call can have four resource calls open at the same time. This
  includes the calls to managed storage.
- The service sees the user and the process of the server. It cannot tell two
  handlers apart, so it must not treat a line as proof of who asks.
- Every handler of the application can use the declared name.
