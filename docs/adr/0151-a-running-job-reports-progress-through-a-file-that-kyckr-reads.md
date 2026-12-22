# ADR 0151: A Running Job Reports Progress Through a File That KYCKR Reads

- Status: Accepted
- Date: 2026-12-21
- Builds on: [ADR 0150](0150-jobs-are-listed-and-stopped-by-role-holders-and-the-operator.md)
- Requested by: the President, 2026-12-21 (KYCKR brief item 7, KY-JOBPROG1)

## Context

A long job, such as a copy or a mirror, must show how far it is: the
bytes done and the bytes in all. The job list showed only
`{id, state, started, ended}`.

A job runs in its own handler process. A report channel through the
handler message protocol, or a helper in each language prelude, would
need a change for each of the 16 job languages and touches code that
other work changes at the same time. A job can also report in a tight
loop. That loop must not cause one store write per report.

## Decision

1. **The model.** Progress is four fields and nothing more:
   `done` and `total` (whole numbers, 0 or more), `unit` (a short word,
   at most 32 characters, such as `bytes` or `files`) and an optional
   `text` (at most 200 characters). There is no free-form map. KYCKR does
   not check that `done` is at most `total`.
2. **How a job reports.** The job calls a small typed function of its
   language prelude. In Go: `JobProgress{}.Report(done, total, unit, note)`.
   The prelude writes the JSON object to the job's progress file: it
   writes a new file and renames it over the old one, so a reader never
   sees half a report. The application never reads a path or a variable
   itself.
3. **How the prelude finds the file.** The server makes the path, inside
   the jobs folder: `<jobs folder>/progress/<id>.json`. When the handler
   supervisor spawns a job run, it puts the path in the process
   environment as `KYCKR_JOB_PROGRESS`. This is an internal contract
   between the server and the prelude, like the other `KYCKR_*` process
   variables. It is not a setting: an application does not set it, and
   no file of the application names it. So the rule that settings are
   properties of the application still holds. A job run always starts a
   new process: `JobProcess` calls `HandlerSupervisor::run_process`,
   which always spawns through `start_process`. Warm processes serve only
   requests, never jobs, so a variable can never reach the wrong job. Outside
   a job the variable is not set and the call does nothing.
4. **The write rate.** The prelude writes the file at most once every
   250 ms; a report that reaches `total` is always written. The server
   writes nothing when a job reports. It reads the file only when a job
   list is asked for, and it saves the last value in the job record once,
   when the job ends. So a loop of 100,000 reports makes at most a few
   file writes and one record write.
5. **What a reader sees.** `@FromJobs` lists and the operator list
   (`GET /.yckr/jobs`, `yckr --k jobs list --json`) carry a `progress`
   object on each job that reported. A job that never reported has no
   `progress` field. A file that is missing, too large (over 4096 bytes)
   or not a valid object is ignored: the reader sees the last saved
   value, or no field.
6. **Where it is kept.** While the job runs, the value lives in the
   progress file. When the job ends in any state
   (`done`, `failed`, `stopped`, `interrupted`), KYCKR copies the last
   value into the job record and removes the file. A server that crashed
   saves it when it next starts and marks the job `interrupted`. So
   progress survives what the job state survives.
7. **No effect on states.** Progress never changes a job's state, its
   times or its limits. A job with `done` equal to `total` is still
   `running` until its handler answers.

## Consequences

- No YCKR marker or check is needed.
- Go has the call now. Every other job language needs the same small call
  in its prelude and one test; until then a job in that language can write
  the file itself from `KYCKR_JOB_PROGRESS`, but the documented way is the
  prelude call.
- A job needs write access to the jobs folder. Jobs do not run in
  Firecracker isolation (KY2230), so this holds.
- The earlier idea, a request header, was dropped: a job worker that takes
  a model (KY1504) never sees its request headers.
