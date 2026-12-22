# ADR 0150: Jobs Are Listed and Stopped by Role Holders and the Operator

- Status: Accepted; point 2 is changed by [ADR 0164](0164-a-job-belongs-to-the-person-who-started-it.md)
- Date: 2026-12-21
- Builds on: [ADR 0149](0149-a-marked-route-changes-outgoing-hosts-in-a-declared-group.md)
  (the same rule for who may use a marked route)
- Requested by: the President, 2026-12-19 (KYCKR slice 24, KY-JOB6)

## Context

KYCKR runs `@Job` workers. A route with `@StartsJob` starts one and a
route with `@StopsJob` stops one (slice 23). The application and the
operator must also see the jobs and stop a job. A job list tells a caller
what other users started, and a stop ends their work, so both need the
same care as the start.

A job's input can hold private data. It must never leave the server
through a list, a log line or a command's output.

## Decision

1. **`@FromJobs("<job>")` gives a route the list of one job.** Each entry
   is `{id, state, started, ended}`. Times are seconds since 1970 (UTC),
   or `null`. The input is never in the list.
2. **Only role holders.** A route method with `@FromJobs` needs `@Allow`
   with a role, as `@StartsJob` and `@StopsJob` do. `@Public` and
   signed-in-only routes stop the start (`KY2230`). The job must be a
   declared `@Job` worker (YCKR `YC1504`, then KYCKR `KY2230`).
3. **The operator uses two commands.** `kyckr jobs list [root] [--json]`
   and `kyckr jobs stop <id> [root]` find the running backend through its
   rendezvous file and send the backend secret. They call
   `GET /.yckr/jobs` and `POST /.yckr/jobs/stop` (the body is the id).
4. **The backend secret is the access rule.** These two paths are behind
   the same backend guard as every other backend path: no secret, or a
   wrong secret, gives 403.
5. **The operator may stop any job.** A `@StopsJob` route stops only jobs
   of the job it names (404 for another id). The operator command stops
   a job of any name. An unknown id gives 404 with `KY2235`.
6. **A stop is a request.** A waiting job becomes `stopped` at once. A
   running job gets a stop signal; it becomes `stopped` when its process
   ends. The command says so.
7. **Jobs off.** With `server.workers: false` the list is empty and a stop
   answers 503 (`KY2236`).

## Consequences

- `KY2214` is gone: every job marker is served.
- The list reads the job records on each call. With the default
  `handlers.jobs.keep` of 1000 finished jobs this is small.
- A key-file backend (`kyckr serve --key-file`) writes no rendezvous
  file, so the commands cannot find it. Adding `--port` and `--key-file`
  to the commands is later work.
- Live log lines of a running job are still not shown.
