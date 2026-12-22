# ADR 0164: A Job Belongs to the Person Who Started It

- Status: Accepted
- Date: 2026-12-22
- Builds on: [ADR 0150](0150-jobs-are-listed-and-stopped-by-role-holders-and-the-operator.md)
  (it changes point 2, "only role holders") and
  [ADR 0155](0155-a-running-job-reports-progress-through-a-file-that-kyckr-reads.md)
- Requested by: the President, 2026-12-22 (KY-JOBOWN1)

## Context

A job route needed `@Allow` with a role, and its list showed every run.
An application where each signed-in person starts their own jobs could not
use the markers: a person must see and stop their own jobs, and must not
learn that other jobs exist.

The list also did not say what a job was for, or why it failed. A Go job
could learn its own id only from the name of an internal file.

## Decision

1. **A job keeps its owner.** The owner is the `id` of the identity that
   started it, or its `user` when it has no `id`. Text and numbers are
   accepted. The record keeps the field name with the value
   (`id:7`, `user:ada`), so an `id` never matches a `user`. A `name` is
   not used, because two people can have the same name.
2. **`@SignedIn` routes may use the job markers.** There `@FromJobs` lists
   only the caller's own jobs and `@StopsJob` stops only those. `@Public`
   routes still stop the start (`KY2230`).
3. **Another person's job is an unknown job.** A stop of it gives the same
   404 and the same `KY2235` text as an id that does not exist.
4. **An admin role is declared, and denied by default.**
   `handlers.jobs.adminrole` names one role. A caller with that role sees
   and stops all jobs on `@SignedIn` routes. Without the setting nobody
   does.
5. **Role routes do not change.** A route with `@Allow` and a role still
   lists and stops every run of its job.
6. **No owner, no start.** On a `@SignedIn` route a caller whose identity
   has no `id` and no `user` gets 403 (`KY2240`), and no job is recorded.
   Otherwise the person could never see or stop that job.
7. **A title comes from one declared input field.**
   `handlers.jobs.titlefield` names a field of the job input. Its text is
   the title, at most 200 characters. ADR 0150 promises that the input is
   never in a list, so KYCKR shows a field only when the application
   names it.
8. **A failed job shows its failure text**, at most 500 characters: the
   message of the thrown error, or the text in the `error` field of the
   handler's answer. For a crash, a passed `mostseconds` or another
   answer, the text is a fixed sentence. KYCKR never copies the process
   output, a stack trace or the job input into it.
9. **A Go job that returns an error answers 500 with that error text.**
   Before, the process ended with a panic and only its output had the text.
   Go routes do not change.
10. **`JobProgress{}.JobId()` gives a Go job its id.** It is a method of the
    type that the prelude already has. Prelude type names are global in a
    handler, so a new type such as `JobInfo` could clash with a model of
    the application. Outside a job the method returns an empty text.
11. **`@ClearsJobs("<job>")` clears finished jobs.** It removes the records
    of the finished jobs that the caller may see: their own on a
    `@SignedIn` route, all for an admin or on a role route. Waiting and
    running jobs stay. The answer is `{job, cleared}`.

## Consequences

- Records of older servers have no owner. On `@SignedIn` routes only an
  admin sees them.
- `title` and `error` are in a list entry only when the job has them. The
  operator list also has `owner`.
- If an identity class changes a person's `id`, that person no longer sees
  their older jobs. An identity class must return the same `id` each time.
- KYCKR does not check that the admin role is a declared role. A wrong
  name gives nobody the right.
- `handlers.jobs.keep` still limits the list.
