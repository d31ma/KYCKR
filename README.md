# KYCKR

KYCKR is a backend framework. You write annotated controllers and services in
the language you know, and KYCKR finds the routes, checks the types and serves
them over HTTP. It is one program, `kyckr`, written in Rust.

> [!IMPORTANT]
> KYCKR is not released yet. There is no download, and commands, settings and
> file formats can still change. Build it from source to try it. No platform is
> marked as supported yet: [docs/SUPPORT_TIERS.md](docs/SUPPORT_TIERS.md) gives
> the state of each one.

## What it does

- **15 languages for handlers**: JavaScript, TypeScript, Python, Java, Groovy,
  Kotlin, C#, F#, PHP, Rust, Dart, Go, Ruby, Lua and C++.
- **Routes from annotations**: a class in `server/controllers/` declares its
  path, and each method declares its HTTP verb. There is no route table to keep.
- **Checked input and output**: the types of a method validate its arguments
  and its answer.
- **Separate processes**: handlers run in their own processes with time limits
  and size limits. A handler that crashes does not stop the server.
- **Limited network access**: a handler can call only the hosts that the
  project lists.
- **Managed storage**: SQLite, PostgreSQL, MySQL, MariaDB, SQL Server, Redis
  and a local document store.
- **Streams, WebSockets, jobs, workers and middleware** in the same project.
- **Built-in test runner** for controllers and services.

KYCKR does not build web pages. The frontend is a separate project,
[KWYCKR](https://github.com/d31ma/KWYCKR). Both share the crates and the file
formats in [YCKR](https://github.com/d31ma/YCKR).

## Build

You need Git and [rustup](https://rustup.rs/). The file `rust-toolchain.toml`
selects the Rust version. The first build downloads the dependencies.

```sh
git clone https://github.com/d31ma/KYCKR.git
cd KYCKR
git switch develop
cargo build --release --locked -p kyckr-cli --bin kyckr --features shipped
./target/release/kyckr --version
```

`--features shipped` adds the PostgreSQL, MySQL, MariaDB, SQL Server and Redis
drivers. Without it, `kyckr` has only the local storage drivers.

## A short example

This example uses JavaScript, so it needs Node.js 24.5 or newer. Make a folder
`hello` with these four files.

`hello/server/services/GreetingService.js`:

```javascript
@Service
class GreetingService {
  /** @returns {string} */
  message() { return 'Hello'; }
}
```

`hello/server/controllers/GreetingController.js`:

```javascript
@RequestRoute("/greeting")
@Public
class GreetingController {
  /** @type {GreetingService} */
  @Needs
  greetingService;

  /** @returns {{ message: string }} */
  @GetRoute
  getGreeting() { return { message: this.greetingService.message() }; }
}
```

`hello/server/tests/GreetingServiceTest.js`:

```javascript
@Test(GreetingTestSetup, {"partition":"tests"})
export default class GreetingServiceTest {
  async testMessageSaysHello() {
    const service = this.construct(GreetingService);
    Assert.equals('Hello', service.message());
  }
}
```

`hello/server/tests/GreetingTestSetup.js`:

```javascript
@TestSetup
class GreetingTestSetup {
  static configure() { return {}; }
}
```

Run the tests, then call the route once:

```sh
./target/release/kyckr test hello
./target/release/kyckr handler invoke server/controllers/GreetingController.js \
  --project hello --route /greeting --method GET
```

Start the server. It prints its address and runs until you press Ctrl+C:

```sh
./target/release/kyckr serve hello --port 9000
```

`kyckr serve` listens only on this computer, and it answers only a caller that
sends the backend secret. A frontend finds the address and the secret by
itself. [docs/SERVER_GUIDE.md](docs/SERVER_GUIDE.md) describes the server.

## Commands

| Command | Purpose |
| --- | --- |
| `kyckr serve [project]` | Serve the project's backend. `--production` runs it as a production server |
| `kyckr test [project]` | Run the tests in `server/tests`. `--coverage` fails when a public method has no test |
| `kyckr doctor [project]` | Report which language tools the project needs, and which are missing |
| `kyckr handler invoke <file>` | Call one handler without a server |
| `kyckr jobs` | List or stop the jobs of a running backend |
| `kyckr cache` | Show or clear the cache |

`kyckr <command> --help` lists the options. The help and the other documents
write `yckr --k <command>`. `yckr` is the launcher from YCKR, and
`yckr --k serve` runs `kyckr serve`.

## Platforms

KYCKR is made for macOS, Linux and Windows, on x64 and arm64. The CI workflow
runs the tests on macOS 15, Ubuntu 24.04 and Windows Server 2025. Some limits
depend on the system: for example, Windows has no system layer that confines
the network access of handlers. See the
[security boundary](docs/SERVER_GUIDE.md#security-boundary).

## Test this repository

The tests need [cargo-nextest](https://nexte.st/). This runs the policy tests,
which are quick to start with:

```sh
cargo nextest run --locked -p kyckr-cli --test retired_name_policy
```

The full suite also needs the tools of every handler language.
[CONTRIBUTING.md](CONTRIBUTING.md#checks-before-you-push) lists all the checks.

## Documentation

- [Server guide](docs/SERVER_GUIDE.md): routes, server, configuration, security
- [Annotations](docs/BACKEND_ANNOTATIONS.md) in each language
- [Application configuration](docs/APPLICATION_CONFIGURATION.md)
- [Managed storage](docs/MANAGED_STORAGE.md)
- [Jobs](docs/JOBS.md)
- [Raw and file answers](docs/RAW_AND_FILE_ANSWERS.md)
- [Architecture](docs/architecture/OVERVIEW.md),
  [decision records](docs/adr/README.md) and
  [threat model](docs/THREAT_MODEL.md)
- [Changelog](CHANGELOG.md)

KYCKR had other names during its development. The decision records and the
changelog keep them. The top of the [decision records](docs/adr/README.md)
says which old name means which current tool.

## Contribute and get help

- [CONTRIBUTING.md](CONTRIBUTING.md) explains how to propose a change.
- [SUPPORT.md](SUPPORT.md) explains where to ask a question or report a bug.
- [SECURITY.md](SECURITY.md) explains how to report a security problem in
  private. Do not open a public issue for one.
- [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) applies to everyone who takes part.

## License

KYCKR is available under the [MIT License](LICENSE). [NOTICE](NOTICE) lists
the licenses of included third-party software.
