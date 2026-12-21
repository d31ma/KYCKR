# ADR 0149: Handler Answer Bodies Stream in Pieces

- Status: Proposed
- Date: 2026-12-21
- Amends: [ADR 0003](0003-supervised-handler-process-protocol.md) (the "future
  streaming extension" for large bodies)
- Requested by: an application that builds a zip of a folder while it sends it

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
   No body field. A `content-length` header is allowed when the handler knows
   the size; otherwise the server uses chunked transfer (HTTP/1.1) or plain
   DATA frames (HTTP/2).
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
  ends the connection without the closing chunk (HTTP/1.1) or with
  `RST_STREAM` `INTERNAL_ERROR` (HTTP/2). A client then sees a failed
  download, never a short success. A wrong `content-length` count is treated
  the same way.
- **Client goes away.** The server stops reading, cancels the invocation like
  `@StreamRoute` does, and the handler process is ended (cold) or retired
  (warm, because its stdout may hold half a piece).
- **Deadline.** The route deadline applies to the time until the head frame.
  After the head, a body has an idle limit: no piece for the route deadline
  ends the answer as a failure. A slow client does not count as idle.
- **HEAD.** The handler runs as for GET; the server sends the head and drops
  the pieces, then cancels the invocation.
- **Ranges.** A handler that sets `accept-ranges: bytes` and a
  `content-length` gets the request's `range` header as usual and may answer
  206 with `content-range` itself. A reader-backed file answer with a known
  size and seek (a file inside a zip or a disk image) is built on this: the
  prelude reads the range header, seeks, and streams only that range.

Go first: a method that returns `*http.Response` whose `Body` is an
`io.Reader` with `ContentLength` -1 or above the inline limit streams it with
these frames. Small answers keep the single `response` frame, so nothing
changes for them.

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
