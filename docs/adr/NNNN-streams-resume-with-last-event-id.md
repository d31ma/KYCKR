# ADR NNNN: Streams Resume with Last-Event-ID

- Status: Accepted (the number is the next free one at merge)
- Date: 2026-12-21
- Amends: [ADR 0058](0058-streams-are-a-route-and-a-request.md) (how a
  `@StreamRoute` stream ends, and its 2026-10-04 Go amendment: the time
  limit no longer sends `event: error`, and a Go handler that returns at
  its request context's end no longer sends `event: end`)
- Builds on: [ADR 0061](0061-topic-events-cross-languages.md) (topic streams
  already send `id:` lines and read `Last-Event-ID`)

## Context

A `@StreamRoute` handler (for example a Go method that returns
`iter.Seq`) is sent to the browser as server-sent events. Today each
event is `data: <json>` with no `id:` line and no `retry:` line.

Every stream has a time limit, `handlers.deadlineseconds` (1 to 300
seconds, 30 by default). At the limit the server stops the handler and
sends `event: error` with `KY2107`. A Go handler that watches its request
context returns a little before the limit, and then the server sends
`event: end`. So a feed, a log follow or a live list ends every 30
seconds. When the browser opens the stream again, the handler starts
from its first event, because nothing tells it where the page stopped.

Each stream also has limits: 256 KiB per event, 64 MiB in total and
100,000 events. A page that stays open for hours reaches the total
limits, and the stream then fails for good.

A handler runs in a handler process. In warm mode (`handlers.isolation.mode`)
one warm process serves one request at a time, and is reused for the next
request (`warm.maxrequests`, `warm.idleseconds`). So an open stream holds
one process for as long as it is open.

Pages want a stream that looks endless. There are two ways to give it.

## Options

### Option 1: a per-route stream life longer than the deadline

A route would declare a longer life, for example one hour, or no end.

- **One process per open page.** Each open stream holds one handler
  process (one warm process) for its whole life. 100 open pages hold 100
  processes. A Go warm process uses about 10 to 20 MB of memory (RSS), so
  this is about 1 to 2 GB. The 100 streams also take 100 places of the
  handler concurrency limit, so other routes wait.
- **Not acceptable as a default.** The cost grows with the number of open
  pages, not with the work done.
- **More rules are needed.** A long life needs an idle limit instead of a
  total limit, a server heartbeat that does not mix with the app's own
  heartbeat, and caps per route and per caller, so that one caller cannot
  hold every process.
- **It still breaks.** A server shutdown, a deploy, a proxy timeout or a
  network change closes the connection anyway. The client must then
  reconnect and continue. So the reconnect contract (option 2) is needed
  in every case.

### Option 2: the reconnect contract (chosen)

The stream ends at the deadline as today, and the browser reconnects and
continues after the last event it received.

- **No long-held process.** A handler process is held for one deadline
  period at most.
- **It survives restarts, deploys and proxies,** because each new
  connection carries its position.
- **Cost:** one process start per deadline period per open page. With warm
  processes this is a reused process, not a new one. With the default 30
  seconds, 100 open pages give about 3 to 4 stream requests per second.
- **The app's heartbeat is an ordinary event.** A handler that wants the
  page to know it is alive yields a heartbeat event (`event: heartbeat`
  in the KWYCKR bus, ADR 0058 amendment of 2026-11-14). The server adds
  none of its own.

## Decision

1. **The server sends `retry: 1000` first.** It is the first line of every
   `@StreamRoute` response, before any event. The browser then waits 1
   second before it reconnects.
2. **Every data event has `id: <n>`.** `n` is a whole number that counts
   up by 1 for each data event of the connection. It starts at 1. When the
   request carries a last event id, it starts at that number plus 1. The
   id comes from the `Last-Event-ID` header, or from the query value
   `lastEventId` when there is no header, because a new `EventSource`
   cannot set headers. When both are present, the header wins. A valid
   value has 1 to 20 of the digits 0 to 9 and fits a 64-bit unsigned
   number. Any other value (empty, negative, a sign, spaces, letters, too
   large), in the header or the query, gets `400` before the handler runs.
   The server never writes the value to a log. The handler cannot set or
   change `n`.
3. **The handler reads `Last-Event-ID`.** It is an ordinary request header
   (Go: `request.Header.Get("Last-Event-ID")`). The server puts the chosen
   value there, also when it came from the query, so the handler has one
   place to read. The handler continues
   after that event number: its first event is event number
   `Last-Event-ID + 1`. The header is caller input, so the handler checks
   it like any other input.
4. **The deadline closes the connection cleanly.** When the hard deadline
   stops the handler (`KY2110`), or the handler returns at or after its
   handler time (for example a Go handler whose request context ended),
   the server closes the connection with no `event: end` and no
   `event: error`. The browser's `EventSource` reconnects by itself after
   the `retry` time and sends `Last-Event-ID`.
5. **The total limits are per connection.** When a connection reaches 64
   MiB or 100,000 events, the server stops the handler and closes the
   connection cleanly in the same way, with the new code `KY2121` in its
   log. The event that crossed the limit is not sent, so the next
   connection starts with it. A page can therefore receive more than
   these limits in total, one connection at a time. The 256 KiB limit for
   one event does not change: such an event is a failure (point 7).
6. **`event: end` means the handler finished before its time.** Only a
   handler that returns before its handler time ends the stream with
   `event: end`. The browser then does not reconnect.
7. **Other failures still send `event: error`.** An error from the
   handler, a panic, an event that cannot be written as JSON, an event
   over 256 KiB or a process that stops for another reason sends
   `event: error` with its code (`KY2107` for an unexpected end), as
   today.
8. **No per-route longer life is built** (option 1).

## Why option 1 is not built now

Option 2 is needed in every case, because connections break at shutdown,
deploy and proxy timeouts. Option 2 alone gives pages an endless stream
at the cost of one (warm) process start per deadline period. Option 1
adds one held process per open page and four new rules (idle limit,
heartbeat, caps per route and per caller). It could come later as a
modest setting, for example a longer life with a low cap, if measured
numbers show that the reconnects cost too much.

## Consequences

- **Handlers must resume.** A handler that ignores `Last-Event-ID` starts
  from its first event again on each connection, while the ids go on
  from `Last-Event-ID + 1`. The page then receives events again that it
  already has. Examples and docs show the resume pattern.
- **The browser must let `EventSource` reconnect.** Only the browser's
  own reconnect sends `Last-Event-ID`. A client that opens a new
  `EventSource` itself (after a backoff, a silence timer or coming back
  online) keeps the last id and passes it as `?lastEventId=`. The KWYCKR
  bus must change for this (its own work, in its own repository).
- **An id is not a secret.** It can appear in URLs, browser history and
  proxy logs. It is only a number and must never carry private data.
- **A clean close is not a failure.** Logs and metrics count `KY2110` and
  `KY2121` closes as normal ends of a connection, not as errors.
- **More stream requests.** Each open page makes one stream request per
  deadline period. Raising `handlers.deadlineseconds` (up to 300) lowers
  this, at the cost of holding a process longer.
- **Ids are per stream, not global.** They count the events of one
  stream for one page. They are not stored on the server; a restart does
  not lose them, because the browser holds the last one.
- **Topic streams do not change.** They already use `id:` and
  `Last-Event-ID` (ADR 0061).
