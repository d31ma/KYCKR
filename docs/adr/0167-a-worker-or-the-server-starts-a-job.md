# ADR 0167: A Worker or the Server Starts a Job

- Status: Accepted
- Date: 2026-12-22
- Builds on: [ADR 0150](0150-jobs-are-listed-and-stopped-by-role-holders-and-the-operator.md)
  and [ADR 0164](0164-a-job-belongs-to-the-person-who-started-it.md)
- Requested by: the President, 2026-12-22 (KY-SCHEDJOB1)

## Context

Some work takes hours and must run without a person, for example a copy
that runs each night. A `@Schedule` worker ends after at most 300 seconds
(`handlers.deadlineseconds`). A `@Job` may run for a day, but only a route
could start it, and a route needs a caller.

## Decision

### A worker starts a job

1. **`@StartsJob("<job>")` on the `POST` method of a `@Schedule` worker.**
   The return value is the job input. The worker does not wait for the job:
   its own run ends at once and keeps its own time limit.
2. **An empty value starts no job.** Empty means nil, null, `None` or no
   answer body. An error, or an answer of 400 or more, also starts no job
   and is logged as a failed worker run, as before.
3. **A full job is not an error for a worker.** When the job has no room,
   the worker run ends well and KYCKR logs nothing. The next run of the
   worker tries again. Each other failure to start is logged.
4. **`mostwaiting: 0` means "run now or not at all".** Before, such a job
   had no room at any time, so nothing could start it. Now it has room while
   fewer than `mostatonce` runs are running. This is the right setting for a
   worker that looks for work each minute: no second run waits behind a run
   that takes hours. Other values work as before.

### The server starts a job

5. **`startwithserver` on the `@Job` marker** starts one run each time the
   server starts. The job takes no input, so no route and no worker can
   start it. When a run of an earlier server start still waits, the server
   adds no second one.
6. **A failure is the state `failed`:** the job threw or returned an error,
   answered 400 or more, crashed, or passed `mostseconds`. Then KYCKR waits
   `restartafterseconds` and starts a new run. Without that key a failed run
   is not started again.
7. **Every other end is final until the next server start.** A run that is
   `done` ended normally. A run that is `stopped` was stopped by a person,
   and a restart would undo that decision. A run that is `interrupted` ended
   with the server.
8. **The number of restarts has a limit.** `handlers.jobs.mostrestarts` in
   `server/application.json` (1 to 100000, default 5) counts the restarts in
   a row. A failed run that ran for 10 minutes or more starts the count
   again, because the job did work in between. After the limit KYCKR logs
   one line and starts the job only with the next server start. The limit is
   a property and not a marker key, because it depends on the place where
   the server runs.
9. **Each restart is a new run** with its own id. The failed runs stay in
   the list with their error text, and `handlers.jobs.keep` limits them.

### Who sees these runs

10. **A run without a person has an owner that is not a person.** The owner
    is `worker:<file name>` or `server:start`. A person's owner starts with
    `id:` or `user:` (ADR 0164), so no person can match it.
11. **Only an admin sees and stops these runs:** the role in
    `handlers.jobs.adminrole` on a `@SignedIn` route, a role holder on an
    `@Allow` route, and the operator commands. The operator list shows the
    owner. For everybody else the run does not exist.

## Consequences

- A stop of the server ends these runs like any other: they get a stop
  signal and become `interrupted`, and no process stays. A wait for a
  restart ends at once.
- While a job waits for its restart there is no run to stop. An operator who
  wants to end the restarts stops the next run.
- The restart count is in memory. A new server start begins at zero.
- With `server.workers: false` neither the workers nor these jobs start.
- A worker that ends during a server stop can still add a waiting run. It
  starts with the next server, because waiting jobs are kept (ADR 0150).
- With `mostwaiting` of 1 or more, a worker that returns a value each minute
  fills the queue of a long job. The rule stays simple: KYCKR does not
  compare inputs.
