# ADR 0169: A Go Job Sees Its Stop and Gets Time to Clean Up

- Status: Accepted
- Date: 2026-12-22
- Builds on: [ADR 0150](0150-jobs-are-listed-and-stopped-by-role-holders-and-the-operator.md),
  [ADR 0155](0155-a-running-job-reports-progress-through-a-file-that-kyckr-reads.md)
- Requested by: the President, 2026-12-22 (KY-JOBSTOP1)

## Context

A stop route, `kyckr jobs stop` and a server shutdown all stop a running
job the same way. The server sends a `cancel` frame on the job's standard
input, waits, and then kills the process and its children.

A Go job never saw that stop, for two reasons:

- The server closed the standard input of every compiled job right after
  the request, so there was no pipe left for the frame.
- The Go prelude read its standard input to the end before the handler
  ran.

So the job ran on for the whole wait and was then killed. A copy job left
a half-written file.

## Decision

1. **Two calls.** `JobProgress{}.Context()` is a `context.Context` that is
   cancelled when the job is stopped or the server shuts down.
   `JobProgress{}.Stopped()` is the same answer as a `bool`. They are
   methods of the type that the prelude already has, so no new global name
   can clash with a model.
2. **How the stop arrives.** For a Go job the server sends the request as
   one length-prefixed frame and keeps the input open. The prelude reads
   that one frame, and a goroutine waits for the `cancel` frame. An input
   that closes also cancels the context: then the server is gone.
3. **The switch between server and prelude** is the process variable
   `KYCKR_JOB_STOP_FRAMES`. It is an internal contract, like
   `KYCKR_JOB_PROGRESS`, and not a setting. KYCKR never passes it on to
   another handler.
4. **The job's own standard input is empty,** as before. The prelude keeps
   the real input for itself, so a program that the job starts can never
   take the frame.
5. **The kill stays.** The wait is the constant `JobProcess::STOP_GRACE`,
   5 seconds. It is not a property. A job that ignores the stop is killed
   when the wait ends. A job that returns earlier ends at once.
6. **A shutdown gives less time.** The server first lets open requests
   finish, then stops the jobs. It gives them 2.5 seconds
   (`ServerDrain::SHUTDOWN` less `ServerRuntime::ABORT_SETTLEMENT`),
   because the whole server must end in time.
7. **What the job reports.** The stop decides the state, not the answer. A
   job that returns after a stop is `stopped`, never `failed` or `done`,
   whether it returns a value or an error, and it has no `error` text.
   After a shutdown it is `interrupted`, so a job with `restart: true`
   runs again at the next start.
8. **The longest time is not a stop.** A job that passes `mostseconds` is
   killed at once and is `failed`, as before.
9. **Outside a job** the context is never cancelled and `Stopped()` is
   `false`.

## What each language has today

| Job language | Can the job see the stop? | What a stop does today |
| --- | --- | --- |
| Go | Yes, with this record | The job has 5 seconds to clean up, then it is killed. |
| JavaScript, TypeScript | No | The runner reads the frame and ends the process at once. The job's code is not told. |
| Python | No | The same as JavaScript. |
| Ruby | No | The same as JavaScript. |
| Java, Kotlin, Groovy | No | No frame is sent. The job runs on and is killed after 5 seconds. |
| C#, F# | No | The same as Java. |
| Rust | No | The same as Java. |
| C++ | No | The same as Java. |
| Dart | No | The same as Java. |
| PHP | No | The same as Java. |
| Lua | No | The same as Java. |

## Consequences

- No YCKR marker or check is needed.
- The input of a Go job now has the limit of a frame, 16 MiB, like the
  input of a JavaScript job.
- Each other language needs its own slice. For JavaScript, Python and Ruby
  the runner must tell the job and wait, in place of ending the process.
  For the compiled languages, PHP and Lua, the server must keep the input
  open and the prelude must read frames, as Go does here.
