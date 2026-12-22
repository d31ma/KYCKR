# Jobs

A job is work that runs longer than a request. KYCKR runs it in its own
handler process, keeps a record of it, and ends it with the server.

## Declare a job

A worker in `server/workers` with a `@Job` marker is a job. Its file name
is the job name: `server/workers/mirror.ts` is the job `mirror`.

```ts
@Job({"mostseconds":600,"mostatonce":1,"mostwaiting":10,"restart":false})
export class Handler {
  static async POST(input: Mirror) {
    return { ok: input.name }
  }
}
```

| Setting | Meaning |
| --- | --- |
| `mostseconds` | The longest time one run may take. A run that passes it ends as `failed`. |
| `mostatonce` | How many runs of this job may run at the same time. |
| `mostwaiting` | How many runs may wait. One more start answers 503 with `Retry-After: 30` (`KY2234`). |
| `restart` | When `true`, a run that the server interrupted starts again at the next start. |

`handlers.jobs.keep` in `server/application.json` sets how many finished
jobs are kept in the list (default 1000).

## Start, stop and list from routes

Every marked route needs `@Allow` with a role. A `@Public` or
signed-in-only route stops the start (`KY2230`).

| Marker | On | Answer |
| --- | --- | --- |
| `@StartsJob("mirror")` | a method; its return value is the job input | 202 `{id, job, state}` |
| `@StopsJob("mirror")` | a method; it returns the job id as text | 200 `{id, job, state}`; an id of another job gives 404 |
| `@FromJobs("mirror")` | one parameter | the list of that job: `[{id, state, started, ended, progress}]` |

```ts
@RequestRoute("/mirrors")
@Allow(Admin)
export class MirrorsController {
  @GetRoute
  getRuns(@FromJobs("mirror") runs: object[]): object[] {
    return runs
  }
}
```

Times are seconds since 1970 (UTC), or `null` when a job has not started
or ended. A job's input is never in a list, an answer or a log line.

## Progress

A running job can report how far it is. In Go, call the prelude:

```go
func (Handler) POST(input Mirror) (Mirror, error) {
	for done := uint64(0); done < total; done += chunk {
		copyChunk(input, done)
		_ = JobProgress{}.Report(done, total, "bytes", "copying photos")
	}
	_ = JobProgress{}.Report(total, total, "bytes", "")
	return input, nil
}
```

A list then shows:

```json
{"done": 1048576, "total": 4194304, "unit": "bytes", "text": "copying photos"}
```

| Field | Meaning |
| --- | --- |
| `done` | A whole number, 0 or more. |
| `total` | A whole number, 0 or more. |
| `unit` | A short word, at most 32 characters, such as `bytes` or `files`. |
| `text` | Optional, at most 200 characters. An empty note leaves it out. |

- The prelude writes the job's progress file (new file, then rename), at
  most once every 250 ms; a report that reaches `total` is always written.
- KYCKR writes nothing when a job reports. It reads the file when a list
  is asked for, and saves the last value in the job record once, when the
  job ends.
- Outside a job the call does nothing. Only Go has the call so far.
- A job that never reports has no `progress` field. A broken, missing or
  too large file (over 4096 bytes) is ignored.
- A job that fails, stops or is interrupted keeps its last progress.
- Progress never changes a job's state.

## States

| State | Meaning |
| --- | --- |
| `waiting` | The job waits for a free place (`mostatonce`). |
| `running` | The job's process runs. |
| `done` | The handler answered with a status below 400. |
| `failed` | The handler failed, answered 400 or more, or passed `mostseconds`. |
| `stopped` | A stop route or `kyckr jobs stop` stopped it. |
| `interrupted` | The server shut down while it ran. |

## Operator commands

The operator commands work on a backend that `yckr --k serve <root>`
started. They find it through its rendezvous file and send the backend
secret. A request without the secret, or with a wrong one, gets 403.

```sh
yckr --k jobs list <root>
yckr --k jobs list <root> --json
yckr --k jobs stop <id> <root>
```

- `jobs list` prints one line per job: id, job, state and the times. With
  `--json` it prints an array of `{id, job, state, created, started,
  ended, progress}`. It never prints a job's input.
- `jobs stop` stops a job of any name. A waiting job becomes `stopped` at
  once. A running job gets a stop signal and becomes `stopped` when its
  process ends. An unknown id fails with `KY2235`.
- With no running backend for the root, the commands fail and say how to
  start one.
- A backend started with `--key-file` writes no rendezvous file, so these
  commands cannot reach it yet.

The commands call two backend paths: `GET /.yckr/jobs` and
`POST /.yckr/jobs/stop` (the body is the id).

## Shutdown

At shutdown waiting jobs stay `waiting`. Running jobs get a stop signal
and a short time, then they are marked `interrupted`. No job process lives
longer than its server. With `server.workers: false` jobs are off: a start
or stop answers 503 (`KY2236`) and the list is empty.

## Codes

| Code | Meaning |
| --- | --- |
| `KY2230` | A marked route has no role, or names a job that is not declared. |
| `KY2234` | Too many waiting jobs. |
| `KY2235` | No job has this id. |
| `KY2236` | Jobs are off (`server.workers: false`). |

See [ADR 0150](adr/0150-jobs-are-listed-and-stopped-by-role-holders-and-the-operator.md)
and [ADR 0155](adr/0155-a-running-job-reports-progress-through-a-file-that-kyckr-reads.md).
