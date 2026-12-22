# ADR 0159: Handler Answer Bodies Stream in Pieces

- Status: Accepted
- Date: 2026-12-21
- Amends: [ADR 0003](0003-supervised-handler-process-protocol.md) (the "future
  streaming extension" for large bodies)
- Requested by: an application that builds a zip of a folder while it sends it
- Amended: 2026-12-22 (a declared length reaches the client and is checked)

## Context

A handler answer travels as one framed message. The frame limit is 16 MiB,
and binary bytes travel as base64 inside it. So a handler cannot send a body
that is bigger than about 12 MiB, and the whole body sits in memory twice:
once in the handler, once in the server.

Some answers are written while they are sent: a zip built on the fly, a log
export, a file read from inside a disk image. Their size can be far above the
frame limit, and sometimes it is not known when the first byte is ready.

`@StreamRoute` already sends many small frames (`event` ... `end`) and the
server turns them into server-sent events. It has a bounded queue, so a slow
client slows the handler. It is meant for events, not for bytes: each event is
UTF-8 text and a stream has a 64 MiB total limit.

## Decision

A handler may answer with a head frame and then body pieces, instead of one
`response` frame. The handler decides at run time; the route needs no new
annotation.

Frames, each one a normal length-prefixed v2 frame with the request id:

1. `{"kind":"head","status":200,"headers":{...}}`: the status and headers.
   No body field. The server sends the body with chunked transfer, or with
   `content-length` when the head has one (see "Declared length"). A head
   without `content-type` gets `application/octet-stream`, so the route's JSON
   answer check never reads a streamed body.
2. `{"kind":"piece","body":{"encoding":"base64","data":"..."}}`: up to
   256 KiB of raw bytes each. Base64 is per piece, never of the whole body.
3. `{"kind":"end"}`: the body is complete.
4. `{"kind":"end","error":{...}}`: the handler failed after the head. The
   error text is logged, never sent to the client.

Rules:

- **No total limit.** Only each frame keeps the 16 MiB frame limit; the server
  rejects a piece above 256 KiB of raw bytes.
- **Back-pressure.** The server holds at most a small fixed number of pieces
  (the same queue size as `@StreamRoute`). When the queue is full it stops
  reading the handler's stdout, so the pipe fills and the handler's write
  blocks. Memory in both processes stays bounded whatever the client speed.
- **Failure after the head.** The status line is already sent, so the server
  ends the connection without the closing chunk. A client then sees a failed
  download, never a short success.
- **Declared length.** A head may have one `content-length` header with a
  plain decimal number. The server sends it to the client and does not use
  chunked transfer, so the client can show the total size. Any other
  `content-length` value is dropped, and the body is sent chunked. The server
  counts the bytes. The piece that reaches the declared length waits until
  the `end` frame arrives, so the client never has all the declared bytes of
  a wrong body:
  - *Shorter*: the handler ends before the declared length. The server ends
    the connection.
  - *Longer*: the handler sends a byte past the declared length. The server
    stops at once. It does not send the waiting piece or the extra bytes,
    ends the connection and retires the process.

  When this happens before the first bytes left the server, the client may
  get a closed connection without any answer.

  Both cases write one `handler.body_failed` log line with `KY2241`, the
  route and the handler. Every other failure after the head writes the same
  event with its own code. The log never has the bytes of the body.
- **Client goes away.** The server drops the piece queue, stops reading and
  retires the warm process (its stdout may hold half a piece).
- **Deadline.** The route deadline applies to the time until the head frame.
  After the head, the handler must send a piece at least once every 60
  seconds, or the answer fails. A slow client does not count as idle.
- **HEAD.** The handler runs as for GET; the server sends the head and drops
  the pieces, then retires the process.
- **After the body.** The warm process is retired after every streamed body,
  also a complete one, and the next request starts a fresh one. The handler
  place (concurrency permit) is given back when the head arrives, not at the
  end of the body. Store and resource calls are not answered after the head.
- **Ranges.** A handler that sets `accept-ranges: bytes` and a
  `content-length` gets the request's `range` header as usual and may answer
  206 with `content-range` itself. A reader-backed file answer with a known
  size and seek (a file inside a zip or a disk image) is built on this: the
  prelude reads the range header, seeks, and streams only that range.

Go first: a method that returns `*http.Response` whose `Body` is an
`io.Reader` with `ContentLength` -1 or above 8 MiB streams it with these
frames, in the default `warm` isolation mode. Small answers keep the single
`response` frame, so nothing changes for them. `process` isolation mode and
the other languages keep the single frame for now.

The Go prelude writes a `ContentLength` of 0 or more into the head as
`content-length`; it replaces a header that the handler set. With
`ContentLength` -1 the body is chunked, unless the handler set a
`content-length` header itself: then that header is the declared length.
A small answer always has a `content-length` with its real size. When
`ContentLength` is above 0 and is not the real size, the prelude sends the
small body with the frames above, so the same check fails the answer. A
`ContentLength` of 0 with a body is Go's "not set" value and is not an error.

The body of a `@FileAnswer` method is the path of a file, not the answer. An
app may set `ContentLength` to the size of the file there, so it is not
compared with the length of the path. The route's answer writer knows the
route, and says so when it claims the piece queue. The client gets the real
size of the file. An answer with a status outside 200 to 299 sends no file, so
its length is checked as usual.

The server keeps the piece queue of a head in a table by request id until the
route's answer writer claims it. A queue that no one claims in 30 seconds is
dropped, and the process is retired.

## Consequences

- A body of any size can leave a handler with memory bounded by the queue.
- Each language prelude needs a way to return a body it writes piece by piece.
- Middleware that rewrites whole bodies (compression of a finished body,
  answer checks) skips streamed bodies.

## Rejected Alternatives

- **Raise the frame limit**: memory still holds the whole body twice, and it
  only moves the limit.
- **A second pipe or socket for raw bytes**: no base64 cost, but a new channel
  per language, more failure states and more process setup. Pieces of 256 KiB
  cost about 33% more bytes on a local pipe; measure before changing.
- **Reuse `event` frames**: they are UTF-8 text with a 64 MiB total, and the
  server would have to guess whether they are events or bytes.
- **Write the body to a temporary file and use `@FileAnswer`**: it needs disk
  space for the whole body, and the first byte waits for the last.
