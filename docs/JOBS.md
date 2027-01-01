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
| `mostwaiting` | How many runs may wait. One more start answers 503 with `Retry-After: 30` (`KY2234`). With `0` no run waits: a start works only while a place is free. Older versions never started a job with `0`. |
| `restart` | When `true`, a run that the server interrupted starts again at the next start. |
| `startwithserver` | When `true`, one run starts with the server. See "Start a job with the server". |
| `restartafterseconds` | Only with `startwithserver`: how long KYCKR waits after a failed run before it starts the job again. |

`handlers.jobs.keep` in `server/application.json` sets how many finished
jobs are kept in the list (default 1000).

## The job input

The value that the start route returns is the job input. The `POST` method
of the worker gets it as its model. The model is a type in `server/models`.
In JavaScript and TypeScript the input is a plain object with the fields of
the model.

`POST` can take the model alone, or the request first and then the model:

| Language | Only the model | The request, then the model |
| --- | --- | --- |
| TypeScript | `static POST(mirror: Mirror): object` | `static POST(request: Request, mirror: Mirror): object` |
| JavaScript | `static POST(mirror)` | `static POST(request, mirror)` |
| Python | `def POST(mirror: Mirror):` | `def POST(request, mirror: Mirror):` |
| Ruby | `def self.POST(mirror)` | `def self.POST(request, mirror)` |
| Lua | `function Handler.POST(mirror)` | `function Handler.POST(request, mirror)` |
| PHP | `public static function POST(Mirror $mirror): array` | `public static function POST(mixed $request, Mirror $mirror): array` |
| Java | `static Map<String, Object> POST(Mirror mirror)` | `static Map<String, Object> POST(HttpExchange request, Mirror mirror)` |
| Groovy | `static Map<String, Object> POST(Mirror mirror)` | `static Map<String, Object> POST(HttpExchange request, Mirror mirror)` |
| Kotlin | `fun POST(mirror: Mirror): Map<String, Any?>` | `fun POST(request: HttpExchange, mirror: Mirror): Map<String, Any?>` |
| C# | `public static object POST(Mirror mirror)` | `public static object POST(HttpRequestMessage request, Mirror mirror)` |
| F# | `static member POST(mirror: Mirror) : obj` | `static member POST(request: HttpRequestMessage, mirror: Mirror) : obj` |
| Dart | `Object? POST(Mirror mirror)` | `Object? POST(Request request, Mirror mirror)` |
| Rust | `fn POST(mirror: Mirror) -> Json` | `fn POST(request: &http::Request<Vec<u8>>, mirror: Mirror) -> Json` |
| Go | `func (Handler) POST(mirror Mirror) (Mirror, error)` | not possible |
| C++ | `Mirror POST(Mirror mirror)` | not possible |

- The request parameter must have the name `request`, and it must be the
  first parameter. A parameter of the request type with another name stops the
  server start (`YC1504`), because it would count as the job input. PHP, Ruby
  and Lua have no such check. A model of your own may have the type name
  `Request`.
- A worker takes at most one model.
- Write one `POST` method in a job worker.

JavaScript, Ruby and Lua have no types in the method line. There a comment
directly above the method names the model. Without it the server does not
start (`YC1504`):

```js
@Job({"mostseconds":60})
export class Handler {
  /**
   * @param {Mirror} mirror
   * @returns {object}
   */
  static POST(mirror) {
    if (mirror.name !== 'photos') {
      throw new Error('the job input did not arrive')
    }
    return { name: mirror.name }
  }
}
```

```ruby
#[Job({"mostseconds":60})]
class Handler
  # @param mirror [Mirror]
  # @return [Hash]
  def self.POST(mirror)
    raise "the job input did not arrive" if mirror.name != "photos"
    { "name" => mirror.name }
  end
end
```

```lua
-- @Job({"mostseconds":60})
---@class Handler
Handler = {}

---@param mirror Mirror
---@return table
function Handler.POST(mirror)
  if mirror.name ~= "photos" then
    error("the job input did not arrive")
  end
  return { name = mirror.name }
end
```

In Ruby and Lua the model must be in `server/models` in the language of the
worker. If it is not there, the server does not start (`YC2015`).

### A worker with a service

In every language a job worker can have both `Needs` and an input. Then
`POST` is an instance method:

```ts
import type { Mirror } from '/models/Mirror.ts';

@Job({"mostseconds":60})
export class Handler {
  @Needs
  names!: MirrorNamesService;

  POST(mirror: Mirror): object {
    if (mirror.name !== this.names.expected()) {
      throw new Error('the job input did not arrive')
    }
    return { name: mirror.name }
  }
}
```

```ruby
#[Job({"mostseconds":60})]
class Handler
  #[Needs]
  # @return [MirrorNamesService]
  attr_reader :names

  # @param mirror [Mirror]
  # @return [Hash]
  def POST(mirror)
    raise "the job input did not arrive" if mirror.name != names.expected
    { "name" => mirror.name }
  end
end
```

```lua
-- @Job({"mostseconds":60})
---@class Handler
Handler = {
  -- @Needs
  ---@type MirrorNamesService
  names = nil,
}

---@param mirror Mirror
---@return table
function Handler:POST(mirror)
  if mirror.name ~= self.names:expected() then
    error("the job input did not arrive")
  end
  return { name = mirror.name }
end
```

The request and then the model work here too, in the languages where the
table above has that form. In Go, a worker with `Needs` takes the model or the
request, never both (`YC2015`).

`request` is the same native request in every worker of a language. It does
not change when the service has an `OnEvent` method.

### The check before the run

The server compares the input with the model before each run. This is the
same in every language. When the input does not fit:

- The worker does not run.
- The job ends as `failed`. It is not run again, also with `restart: true`.
- The `error` of the job starts with `The job input does not fit:`. It names
  the field or the model, never the value.

| The input | `error` |
| --- | --- |
| misses a field | `The job input does not fit: 'body.size' is required.` |
| has a field that the model does not have | `The job input does not fit: 'body' contains a field not declared in Mirror.` |
| has a value of another type | `The job input does not fit: 'body.size' must be a number.` |

`body` is the whole input, and `body.size` is its field `size`.

- `null` fits only a field that is optional. In Go, an empty (`nil`) list
  becomes `null`. So a Go worker that starts a job must return an empty list
  and not `nil`, or the field must have `omitempty`.
- Field names must be equal, also in upper and lower case.
- A number must fit the number type of the model. For example, 300 does not
  fit a `uint8`.
- Keep the input below 1 MiB when a route starts the job, and below 8 MiB
  when a worker starts it.
- A waiting job keeps its input when you deploy a new version. If the new
  model does not fit that input, the job fails.
- The check needs a model. When the server cannot read the input type as a
  model, the job runs without the check. An example is a list type in Lua,
  such as `Mirror[]`.

## Start, stop and list from routes

Every marked route needs `@SignedIn`, or `@Allow` with a role. A `@Public`
route stops the start (`KY2230`). See "Whose jobs" below for what each
caller sees.

| Marker | On | Answer |
| --- | --- | --- |
| `@StartsJob("mirror")` | a method; its return value is the job input | 202 `{id, job, state}` |
| `@StopsJob("mirror")` | a method; it returns the job id as text | 200 `{id, job, state}`; an unknown id, or an id the caller may not see, gives 404 |
| `@ClearsJobs("mirror")` | a method; its return value is not used | 200 `{job, cleared}`: how many finished jobs left the list |
| `@FromJobs("mirror")` | one parameter | the list of that job: `[{id, state, started, ended, title, error, progress}]` |

```ts
@RequestRoute("/mirrors")
@Allow(Admin)
export class MirrorsController {
  @GetRoute
  getRuns(@FromJobs("mirror") runs: Run[]): Run[] {
    return runs
  }
}
```

Times are seconds since 1970 (UTC), or `null` when a job has not started
or ended. `title`, `error` and `progress` are there only when the job has
them. A job's input is never in a list, an answer or a log line; the one
exception is the title field that the application names.

## Refuse to start a job

A `@StartsJob` route may refuse. Then:

- No job starts, and the caller gets no job id.
- The server writes no job record, so the list does not change.
- The refused start takes no place. The next start can use it.

| Language | How the route refuses |
| --- | --- |
| Go | returns `(Copy, error)` with an error that is not `nil` |
| Rust | returns `Result<Copy, E>` with `Err(...)` |
| JavaScript, TypeScript | `throw new Error(...)` |
| Python | `raise ValueError(...)` |
| Ruby | `raise "..."` |
| Lua | `error("...")` |
| PHP | `throw new \RuntimeException(...)` |
| Java, Groovy | `throw new IllegalStateException(...)` |
| Kotlin | `throw IllegalStateException(...)` |
| C# | `throw new System.InvalidOperationException(...)` |
| F# | `failwith "..."` |
| Dart | `throw StateError(...)` |
| C++ | `throw std::runtime_error(...)` |

The table shows one error type for each language. Your own error types work
in the same way.

| Does a `@HandlesError` method take this error? | The caller gets |
| --- | --- |
| yes | the answer of that method, for example 409 |
| no, or the project has no such method | 500, without the text of the error |

In Go:

```go
// @PostRoute
// @StartsJob("copy")
func (controller *CheckedController) PostChecked(
	// @FromBody
	input Copy,
) (Copy, error) {
	switch input.Title {
	case "full":
		return input, &DiskFull{}
	}
	return input, nil
}
```

In Rust:

```rust
#[PostRoute]
#[StartsJob("copy")]
fn post_checked(&self, #[FromBody] input: Copy) -> Result<Copy, Box<dyn std::error::Error>> {
    match input.title.as_str() {
        "full" => Err(Box::new(DiskFull)),
        _ => Ok(input),
    }
}
```

This error method answers 409 for `DiskFull`:

```rust
#[HandlesError]
#[ResponseStatus(409)]
fn full(&self, failure: &DiskFull) -> Problem {
    Problem { code: String::from("disk-full") }
}
```

- In Rust, `E` can be any error type, for example `std::io::Error`. Write
  both types. A short name with one type, such as `Result<Copy>`, stops the
  server start with `YC1504`.
- The `@HandlesError` method must answer with a status from 400 to 599. When
  it builds its own answer with a success status, such as 201, no job starts,
  the caller gets 500, and the log has a `route.answer_mismatch` line.

## Start a job from a worker

A `@Schedule` worker ends after at most `handlers.deadlineseconds`. For
longer work it starts a job. Put `@StartsJob` on its `POST` method; the
return value is the job input:

```go
// @Schedule({"fixedDelaySeconds":60})
type Handler struct{}

// @StartsJob("mirror")
func (handler Handler) POST() (*Mirror, error) {
	if !handler.isTime() {
		return nil, nil
	}
	return &Mirror{Name: "photos"}, nil
}
```

- An empty value (nil, null, `None`) starts no job.
- An error starts no job, and the worker run is logged as failed.
- The worker does not wait for the job.
- When the job is full, the worker run ends well and nothing is logged. The
  next run tries again. Use `"mostwaiting":0` when a run must not wait
  behind a run that takes hours.

## Start a job with the server

```go
// @Job({"mostseconds":86400,"startwithserver":true,"restartafterseconds":30})
type Handler struct{}

func (Handler) POST() error {
	return watchFolders()
}
```

One run starts each time the server starts. The job takes no input, so no
route and no worker can start it.

| The run ends as | What KYCKR does |
| --- | --- |
| `failed` (an error, 400 or more, a crash, or `mostseconds` passed) | waits `restartafterseconds`, then starts a new run |
| `done` | nothing, until the next server start |
| `stopped` | nothing, until the next server start |
| `interrupted` (the server stopped) | the next server start begins a new run |

- Without `restartafterseconds` a failed run is not started again.
- `handlers.jobs.mostrestarts` in `server/application.json` limits the
  restarts in a row (default 5). A failed run that ran for 10 minutes or
  more starts the count again. After the limit KYCKR logs one line and
  waits for the next server start.
- Each restart is a new run in the list. The failed ones keep their error.

## Whose jobs

A job belongs to the person who started it: the `id` of their identity, or
the `user` when there is no `id`.

| Route | The list shows | A stop or a clear works on |
| --- | --- | --- |
| `@SignedIn` | the caller's own jobs | the caller's own jobs |
| `@SignedIn`, caller has the admin role | all jobs | all jobs |
| `@Allow` with a role | all jobs | all jobs |

```ts
@RequestRoute("/copies")
@SignedIn
export class CopiesController {
  @PostRoute
  @StartsJob("copy")
  postCopy(@FromBody input: Copy): Copy {
    return input
  }

  @GetRoute
  getCopies(@FromJobs("copy") copies: Run[]): Run[] {
    return copies
  }
}
```

- A run that a worker or the server started belongs to no person. Only an
  admin, a role holder on an `@Allow` route and the operator see and stop
  it. The operator list shows its owner as `worker:<file name>` or
  `server:start`.
- A clear removes only finished jobs. Waiting and running jobs stay.
- `Run` is a model of the application with the fields it wants from the
  list, or leave the parameter untyped in JavaScript.
- A stop of another person's job answers exactly like an id that does not
  exist: 404 with `KY2235`.
- `handlers.jobs.adminrole` in `server/application.json` names the admin
  role, for example `"Admin"`. Without it nobody is an admin.
- A caller whose identity has no `id` and no `user` cannot start a job on a
  `@SignedIn` route: 403 with `KY2240`. A `name` is not enough, because two
  people can have the same name.
- The identity class must return the same `id` for a person each time.

## Title and failure text

`handlers.jobs.titlefield` names one field of the job input, for example
`"title"`. When a start route returns `{"title": "Copy 3 items", ...}`, the
list shows `"title": "Copy 3 items"` (at most 200 characters). The whole
input still goes to the job.

A failed job has an `error` text of at most 500 characters:

| The job | `error` |
| --- | --- |
| throws an error, or returns one in Go | the text of that error |
| answers 400 or more with an `error` text field | that text |
| has an input that does not fit its model | `The job input does not fit: ...` See "The check before the run". |
| answers 400 or more without one | `The job answered with status 422.` |
| passes `mostseconds` | `The job passed its longest time.` |
| crashes | `The job's process ended with an error.` |

KYCKR adds no process output, stack trace or input to it. The person who
started the job reads this text, so do not put a secret in an error.

## Progress

A running job can report how far it is. Every language has the call. It
needs no import:

| Language | The call |
| --- | --- |
| JavaScript, TypeScript | `JobProgress.report(3, 9, "bytes", "copying")` |
| Python, Ruby, Lua | `JobProgress.report(3, 9, "bytes", "copying")` |
| Java, Groovy | `JobProgress.report(3, 9, "bytes", "copying")` |
| Kotlin, Dart | `JobProgress.report(3, 9, "bytes", "copying")` |
| C#, F# | `JobProgress.Report(3, 9, "bytes", "copying")` |
| PHP, Rust, C++ | `JobProgress::report(3, 9, "bytes", "copying")` |
| Go | `JobProgress{}.Report(3, 9, "bytes", "copying")` |

The four arguments are always in this order, and all four are needed:

| Argument | Field in the list | Meaning |
| --- | --- | --- |
| 1 | `done` | A whole number, 0 or more. |
| 2 | `total` | A whole number, 0 or more. |
| 3 | `unit` | A short word, at most 32 characters, such as `bytes` or `files`. |
| 4 | `text` | A note, at most 200 characters. With `""` the list has no `text`. |

A Python job that reports three times:

```python
class Handler:
    @staticmethod
    def POST(request):
        JobProgress.report(3, 9, "bytes", "copying")
        JobProgress.report(4, 9, "bytes", "copying")
        JobProgress.report(9, 9, "bytes", "")
        return {"failed": False}
```

A list then shows, for example:

```json
{"done": 3, "total": 9, "unit": "bytes", "text": "copying"}
```

How often a report is written:

| Language | Limit |
| --- | --- |
| Lua | at most one time in each second of the clock |
| all others | at most one time every 250 ms |

A report between two writes is left out, without an error. A report that
reaches `total` is always written.

When the report cannot be written:

| Language | What happens |
| --- | --- |
| Go | `Report` returns an `error`. |
| Rust | `report` returns a `std::io::Result<()>`. Use `?`, or `let _ =` to go on without it. |
| Java | The call throws `java.io.IOException`. The method must catch it or declare it with `throws`. |
| all others | The call throws the normal error of the language. |

- In Kotlin `done` and `total` are `Long`. Write `.toLong()` after an `Int`
  variable.
- In a PHP file with a namespace, write `\JobProgress::report(...)`.
- In Dart the call needs no `await`.
- KYCKR writes the job's progress file (new file, then rename). It reads the
  file when a list is asked for, and saves the last value in the job record
  once, when the job ends.
- Outside a job the call does nothing.
- A job that never reports has no `progress` field. A broken, missing or
  too large file (over 4096 bytes) is ignored.
- A job that fails, stops or is interrupted keeps its last progress.
- Progress never changes a job's state.

### Your own type with the name JobProgress

`JobProgress` is now a name of KYCKR in every language. Give your own type
another name:

| Language | What happens with your own `JobProgress` |
| --- | --- |
| Go | The server does not start (`KY1380`). |
| Java, Kotlin | A type in the default package does not compile. |
| C#, Dart, Rust, C++ | A type at the top level, outside a namespace or module, does not compile. |
| PHP | A class in the global namespace stops every PHP handler, not only jobs. |
| Ruby | A required file with `class JobProgress < SomeParent` stops with "superclass mismatch". A class in the handler file hides the KYCKR one. |
| TypeScript | A global declaration clashes with the KYCKR types file. |
| JavaScript, Python, F#, Lua | Your own type hides the KYCKR one, so its `report` is not there. |

## The id of the running job

A Go job reads its own id from the prelude:

```go
id := JobProgress{}.JobId()
```

It is the `id` of the start answer and of the list. Outside a job it is an
empty text. Only Go has the call so far.

## See a stop and clean up

A Go job can see that it was stopped, and has 5 seconds to clean up:

```go
func (Handler) POST(input Mirror) (Mirror, error) {
	stop := JobProgress{}.Context()
	for _, name := range input.Names {
		if failure := copyFile(stop, name); failure != nil {
			_ = os.Remove(name + ".part")
			return input, failure
		}
	}
	return input, nil
}
```

| Call | Answer |
| --- | --- |
| `JobProgress{}.Context()` | A `context.Context`. It is cancelled when a stop route or `kyckr jobs stop` stops the job, or when the server shuts down. Give it to `exec.CommandContext` or `http.NewRequestWithContext`, or wait for `Done()`. |
| `JobProgress{}.Stopped()` | `true` after the same moment. |

- In the head of a `for` or an `if`, Go needs a variable:
  `progress := JobProgress{}`, then `for !progress.Stopped() {`.
- A job that returns after a stop is `stopped`, whatever it returns. It is
  never `failed`.
- A job that does not return in 5 seconds is killed, with the programs it
  started. The time is fixed.
- At a server shutdown a job has 2.5 seconds, and its state is
  `interrupted`. With `restart: true` it runs again, so clean up in a way
  that lets a new run start from the beginning.
- A job that passes `mostseconds` is killed at once, with no time to clean
  up.
- Outside a job the context is never cancelled.
- Only Go has the calls so far. A job in another language cannot see its
  stop. [ADR 0169](adr/0169-a-go-job-sees-its-stop-and-gets-time-to-clean-up.md)
  has a table of what each language does.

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
  ended, owner, title, error, progress}`. It never prints a job's input.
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
and 2.5 seconds, then they are marked `interrupted`. No job process lives
longer than its server. With `server.workers: false` jobs are off: a start
or stop answers 503 (`KY2236`) and the list is empty.

## One server for each job folder

A server that has jobs locks its job folder (`handlers.jobs.folder`) while it
runs.

- A second server on the same computer does not start: it stops with
  `KY2231`. This also holds on an NFS disk on macOS.
- Two computers must not use the same job folder. This is not supported, and
  KYCKR may not notice it. Give each server its own folder.
- When the disk cannot give a lock, the server stops with `KY2232` and shows
  the error of the system.

## Codes

| Code | Meaning |
| --- | --- |
| `KY2230` | A marked route is `@Public`, names a job that is not declared, or a `handlers.jobs` setting is wrong. |
| `KY2231` | Another server uses this job folder. |
| `KY2232` | The job folder, or a file in it, cannot be used or locked. The text shows the error of the system. |
| `KY2233` | A job cannot change from its state to the asked state. |
| `KY2234` | Too many waiting jobs. |
| `KY2235` | No job has this id. |
| `KY2236` | Jobs are off (`server.workers: false`). |
| `KY2240` | The caller's identity has no `id` and no `user`, so the job would have no owner. |

See [ADR 0150](adr/0150-jobs-are-listed-and-stopped-by-role-holders-and-the-operator.md),
[ADR 0155](adr/0155-a-running-job-reports-progress-through-a-file-that-kyckr-reads.md),
[ADR 0164](adr/0164-a-job-belongs-to-the-person-who-started-it.md),
[ADR 0167](adr/0167-a-worker-or-the-server-starts-a-job.md) and
[ADR 0169](adr/0169-a-go-job-sees-its-stop-and-gets-time-to-clean-up.md).
