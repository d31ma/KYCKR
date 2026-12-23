# Contributing to KYCKR

Thank you for your help. Small, focused changes are the easiest to review. For
a large change, open an issue first, so we can agree on the result.

## Before You Start

Read these documents in this order:

1. `CONTEXT.md`;
2. `docs/PROJECT_PLAN.md`;
3. `docs/architecture/OVERVIEW.md`;
4. the architecture decision records (ADRs) and schemas that apply to your
   change;
5. `docs/ENGINEERING_STANDARDS.md`;
6. `docs/THREAT_MODEL.md`, if your work touches a security boundary.

## Toolchain

Install `rustup`. The repository selects the exact toolchain from
`rust-toolchain.toml` automatically.

```text
rustup show
cargo --version
```

Both commands must report `1.97.1`. Another package manager can put its own
`cargo` earlier on `PATH` than the Rustup shims. If that happens, do one of
these:

- run commands with `rustup run 1.97.1`;
- add the directory of `rustup which --toolchain 1.97.1 cargo` to the start
  of `PATH`.

The tests start real handler processes, so they need these tools:

| Tests | Tools needed |
| --- | --- |
| Policy tests, library tests without handlers | Rust only. |
| JavaScript, TypeScript and Python handlers | Node.js 24.5 or newer as `node` (the outgoing request guard refuses older Node.js, ADR 0068), and CPython as `python3` (`python` on Windows). On Windows, use Node.js 24.20.0 or newer: older releases can abort as a test's Node process exits (`UV_HANDLE_CLOSING`, nodejs/node#56645). |
| Handlers in the other languages | The tools of that language. `kyckr doctor <project>` names them. `.github/workflows/rust-ci.yml` shows the versions that CI installs. |
| `bun run typecheck` | Bun 1.4.3 or newer, after `bun install`. |

Install [cargo-nextest](https://nexte.st/) to run the tests and
[cargo-deny](https://embarkstudios.github.io/cargo-deny/) to check the
dependencies.

## Writing Code

Write code that a new graduate who reads English as a second language can
understand on the first read.

- Write the simplest code that works.
- Name things with common, literal English words. Do not use idioms, slang,
  puns, rare words or abbreviations that the code does not explain.
- Keep functions short. Put one step on each line.
- Use early returns instead of deep nesting.
- Do not use clever tricks, dense one-line expressions or long chains that a
  reader must untangle.
- Choose the plain construct over the advanced one, unless the plain one is
  wrong. For example, use a loop instead of a fold, and an `if` instead of a
  table of closures.
- Write no comments. Names and structure must explain the code. If code needs
  a comment, rename or restructure it. Keep only the comments that a tool
  reads, such as JSDoc type tags, `@ts-` and lint directives, license headers
  and the clap `///` documentation of the CLI.
- Do not declare variables or constants at file (module) level. Put them in a
  class or type:
  - JavaScript and TypeScript: `static` fields of a class.
  - Rust: associated `const` items in an `impl` block. A lazily created
    `static` goes inside the function that returns it.
  - Python, Dart, Kotlin, Swift and PHP: class attributes or static fields.
- The only file-level code allowed besides imports, types, functions and
  classes is the code that defines the framework's decorators and
  annotations.

## Try a Handler by Hand

Use the compiled binary to call one handler of a project without a server:

```sh
cargo run --locked -p kyckr-cli --bin kyckr -- handler invoke \
  server/controllers/GreetingController.js \
  --project hello --route /greeting --method GET
```

The [README](README.md#a-short-example) has the files of this example. Read
`docs/PHASE_2_SPEC.md` before you change source discovery, wire framing, error
codes, process lifecycle, environment inheritance or adapter behavior.

## Checks Before You Push

During your work, run the tests of the code you change, for example:

```sh
cargo nextest run --locked -p kyckr-storage --lib
```

This is the full gate. Run it from the repository root before a large change is
merged:

```sh
cargo fmt --check
cargo check --workspace --all-targets --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --features shipped --locked -- -D warnings
cargo nextest run --workspace --all-targets --features shipped --locked --no-tests=fail
cargo nextest run --workspace --all-targets --all-features --locked --no-tests=fail
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps --locked
cargo deny check advisories bans licenses sources
```

The nextest runs include `repository_policy`, whose test
`the_shipped_binary_builds_in_release_mode` builds the shipped release binary
(`bun run test:release-build` runs the same command). A targeted run always
includes `binary(repository_policy)`: some errors show only in a release build.

Some files also have their own `bun run test:*` checks.
[`docs/testing/touch-x-run-y.md`](docs/testing/touch-x-run-y.md) lists them.

Coverage must be at least 80% for lines, functions and regions, measured over
the whole workspace:

```sh
cargo llvm-cov nextest --workspace --all-features --locked \
  --fail-under-lines 80 --fail-under-functions 80 --fail-under-regions 80
```

CI runs this command. It needs `cargo-llvm-cov`. The machine contracts and
their schema tests live in [YCKR](https://github.com/d31ma/YCKR).

## Branches and Pull Requests

- `develop` is the branch for all new work. `main` holds released code.
- Fork the repository, and make your branch from `develop`. Name it
  `feat/<name>` or `fix/<name>`.
- Open your pull request against `develop`.
- Rebase your branch when `develop` moved. Do not add merge commits.
- GitHub Actions does not run on a pull request into `develop`. Say in the
  pull request which checks you ran and what they printed. A maintainer runs
  the checks again before the merge.
- CI runs on GitHub for the release pull request from `develop` into `main`.
- Your contribution is under the [MIT License](LICENSE), like the project.

## Change Shape

- Work in a branch with one purpose. Submit small vertical slices.
- Write down acceptance criteria that can be observed before you implement.
- First add the smallest behavior test that fails.
- Include negative tests and boundary tests.
- If the behavior affects contracts, the threat model, the support tiers
  ([docs/SUPPORT_TIERS.md](docs/SUPPORT_TIERS.md)) or the documentation,
  update them in the same change.
- Do not add empty crates or placeholder modules.
- Do not mix generated output with unrelated handwritten refactors.

## Commit and Pull Request Expectations

Every important pull request describes:

- the invariant or the result for the user;
- the effect on compatibility;
- what happens on failure and how the system recovers;
- the security effects;
- evidence from local validation;
- native evidence for any claim about a platform.

Changes to generated artifacts and dependency lock files must be on purpose
and easy to review.

## Reporting Security Problems

Do not open a public issue for a vulnerability you suspect. Follow
[SECURITY.md](SECURITY.md).
