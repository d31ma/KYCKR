# KYCKR Release Engineering

Paths that start with `<front-end>/` are in the front-end repository. In a path
or a name, `<front-end>` stands for its name.

## Release Boundary

Engineering phases 0–7 implement:

- the compiler;
- the supervised server boundary;
- view semantics and islands;
- five native host families;
- migration tooling;
- automation for enterprise qualification.

`VERSION` records the product release identity. The internal Cargo package
identity stays `0.0.0-phase4`. This way, nobody can mistake package metadata
for the public product version.

Stable KYCKR releases keep the existing product identity, which uses UTC
CalVer (calendar versioning). Internal Rust package versions are
implementation metadata. They do not replace the product version in `VERSION`
and in the artifact manifest. The build embeds `VERSION` at compile time in
`kyckr --version` and in native artifact manifests. So when the release identity
changes, the executable cannot keep reporting the internal Cargo version.
`kyckr --version` also prints the commit of the build after the version, such
as `26.12.03.07 (70ab225d67ce)`. A build outside a git repository prints only
the version. A script that needs the version reads the first word.

The version form is `YY.MM.WW.DD`, taken from the UTC release date: the
two-digit year, the month, the week of the month and the ISO weekday
(Monday is `01`). Weeks start on Monday, and week `01` is the week that holds
the 1st, so a month can have a week `06`. For example, 2026-12-20 is
`26.12.03.07`. `VERSION`, the tag (`v26.12.03.07`), the release branch and
`website/client/manifest.json` use this four-part form. `package.json` and
`website/package.json` use the three-part form of the same date,
`YY.MM.WWDD` (`26.12.307`), because npm takes only three numbers. A second
release on the same day adds `-1`, `-2` to both forms. Old tags keep the old
form `YY.WW.DD` (ISO week), for example `v26.46.02`, and stay readable.

Versions are ordered by date, never by number: in 2026 a new version such as
`26.12.03.07` is a smaller number than an old one such as `26.46.02`.
`scripts/release/release-version.mjs` is the one rule that reads, checks,
converts and compares both forms. It is an unchanged copy of the YCKR file;
its test checks the copy's SHA-256. The publish workflow checks `VERSION`
with it, compares the package files with the three-part form, and checks that
the changelog heading's date gives the version. The release smoke test
compares the first word of `kyckr --version` with the exact four-part text.

## Branch Model

- The Rust cutover is complete. `develop` is the integration branch, and
  `main` is the release branch.
- Feature and fix branches use `feat/*` or `fix/*` and start from
  `origin/develop`. After their local gates pass, they are fast-forwarded into
  `develop`.
- A release reaches `main` through a pull request from `develop`. That pull
  request is the only time GitHub Actions runs the full CI.
- Release branches use `release/<YY.MM.WW.DD>` (UTC date). Create them from the
  updated remote default branch after the implementation is merged. Keep them forever.
- Keep old rewrite branches and local-recovery branches for comparison. Do
  not replace all of main with a recovered source tree.
- Never force-push release history. Never move an existing version tag.

## Release Inputs

Every release comes from:

- an immutable commit and an annotated tag;
- the exact `VERSION`;
- the committed `Cargo.lock`;
- the exact `rust-toolchain.toml`;
- pinned GitHub Actions;
- canonical contract versions;
- clean, temporary native builders;
- an explicit `SOURCE_DATE_EPOCH`.

## Required Artifacts

A KYCKR release ships only these files:

- one `kyckr` executable for each target, named `kyckr-<platform>`
  (`kyckr-linux-x64`, `kyckr-linux-arm64`, `kyckr-macos-x64`,
  `kyckr-macos-arm64`, `kyckr-windows-x64.exe`, `kyckr-windows-arm64.exe`),
  built with `cargo auditable build --release --locked -p kyckr-cli --bin kyckr
  --features shipped`;
- one `<executable>.sha256` for each executable, with the one line that
  `sha256sum` writes and checks: the SHA-256, two spaces and the file name;
- `kyckr-<version>-sbom.cdx.tar.gz`;
- `kyckr-site-<version>.zip`, the website of this version, and its
  `kyckr-site-<version>.zip.sha256`;
- `SHA256SUMS`, one `<file>.sigstore.json` for each file, `LICENSE` and
  `NOTICE`.

The release itself holds no installer script and no target archive. The
installers are two files in this repository, and people download them from the
tag of the release:

- macOS and Linux:
  `https://raw.githubusercontent.com/d31ma/KYCKR/v<version>/install.sh`
- Windows:
  `https://raw.githubusercontent.com/d31ma/KYCKR/v<version>/install.ps1`

Each installer downloads the executable for the machine from the release of
one fixed version. It checks the file against `SHA256SUMS` and installs it as
`kyckr` (`kyckr.exe` on Windows). The version commit changes the version in
both installers together with `VERSION`. `bun run test:install-script` fails
when they differ.

The release contains:

- SHA-256 checksums that fail closed (any mismatch counts as a failure);
- a CycloneDX SBOM (software bill of materials);
- signed build provenance;
- keyless Sigstore signatures bound to the release workflow;
- release notes for people to read.

## Release CI

The Rust release workflow runs in CI (continuous integration). A tag starts
it, and it never creates its own tag. It:

1. verifies the tag, `VERSION`, the changelog, and the commit state;
2. runs all CI and compatibility gates;
3. builds `kyckr` on native runners for each target, with the shipped
   features;
4. runs `kyckr --version` on each runner and checks its first word against
   `VERSION`;
5. generates an SBOM, and checksums from the files it is about to upload:
   `scripts/release/program-checksums.mjs` writes the `.sha256` file of each
   executable and stops when one of the six is missing, and `SHA256SUMS`
   covers every file. The `site` job builds the website zip and its `.sha256`
   file (see [Website](#website));
6. creates an attestation for every published file;
7. prepares a draft titled `KYCKR <version>` that is not public, from the
   tag that already exists;
8. downloads the prepared assets on Linux x64/arm64, macOS x64/arm64, and
   Windows x64/arm64;
9. checks that the release holds only the files listed above, and verifies
   every checksum, GitHub provenance attestation, and Sigstore signature;
10. runs `scripts/release/kyckr-smoke.mjs` on each downloaded executable: it
    checks `--version`, serves one JavaScript controller with
    `kyckr serve <project> --key-file <file>`, and expects 200 with the
    backend secret and 403 without it;
11. makes the release public only after every verification succeeds.

The workflow never creates or moves a tag. It never overwrites a release
asset. If a verification fails, the draft stays non-public so that people can
investigate.

### Website

The site of KYCKR is `https://k.yckr.dev`. A release builds the website zip but
never publishes it. A maintainer starts the deployment by hand.

**The zip.** The `site` job of `publish.yml` builds the site from the release
commit. `scripts/ci/install-site-tools.mjs` first builds the two site tools
from their pinned commits: the launcher commit in `Cargo.lock` and the commit
in the pin file in `website/`. The zip has its own name,
`kyckr-site-<version>.zip`, and holds `site-version.json` with the version and
the commit. The release cannot finish without it.

**The deployment.** `site-deploy.yml` starts only by hand, after the release is
public. It has two inputs:

- `action`: `deploy` or `rollback`;
- `version`: the released version in the form `YY.MM.WW.DD`, without the `v`.

```sh
gh workflow run site-deploy.yml -f action=deploy -f version=<version>
gh workflow run site-deploy.yml -f action=rollback -f version=<earlier version>
```

It stops before it changes anything when the version has another form, when
the release tag does not exist, or when the zip does not match its `.sha256`
file. A `deploy` then waits up to 20 minutes until the commit status
`site-staging/k3s` says that the same zip passed staging. A `rollback` puts the
zip of an earlier release back at once, without that wait. After each
deployment the workflow probes the site. When a probe fails, it puts the
version back that production served before.

**The host.** `.github/site-deploy.json` names the host: `appId` and `role`.
Both are empty today, because PaaS has no entry for this site yet, so every
deployment stops with `k.yckr.dev has no host yet`. PaaS must first add the
site with its own app, domain and role. It never reuses the app of another
site. The GitHub environment `site-production` must exist and accept only
`main`.

### Dry Run

Before a release PR, run the workflow's dry run on the branch you mean to
release, so the native artifact jobs and the release checks run on GitHub's
runners with the toolchains the workflow installs:

```sh
gh workflow run publish.yml --ref <branch> -f dry_run=true
```

A dry run takes no tag. It builds all six `kyckr` executables and the website
zip. It then runs
every check of the staged-release verification on those executables, with
checksums made from them.
It skips the full qualification suite, the SBOM, every attestation and Sigstore
step, and it never creates, edits or downloads a release.

Cross-building may add to the matrix. It never replaces native evidence for
promotion.

Release qualification always runs on GitHub-hosted runners. `rust-ci.yml`
chooses a self-hosted runner only for pushes to branches when
`KYCKR_SELF_HOSTED` is `true`, and a release tag is not a branch.
[SELF_HOSTED_RUNNERS.md](SELF_HOSTED_RUNNERS.md) describes the self-hosted
runners that maintainers can use for branch CI.

[RECONCILIATION.md](RECONCILIATION.md) lists the local features being
reconciled. Its acceptance gates must pass on the actual downloaded draft
assets, not only on a local developer executable. The existing `v26.35.07`
assets never change. The restored features and the input-focus fix need a new
qualified version.

## Failure Policy

If the gate for one platform fails, downgrade or leave out that platform. Do
not label it wrongly and do not disable the gate. Security fixes for healthy
targets do not have to wait for an unrelated preview platform. However, the
release notes must state the exact reduced matrix.

Never skip a contract, security, upgrade, rollback, packaging, or native
execution test only to keep the release matrix green.

## Rollback

Before a release can be supported:

- installer changes have an uninstall and rollback plan;
- every persistent format has fixtures for forward and backward
  compatibility;
- irreversible migrations are explicit and require a verified backup;
- the previous supported binary can be reinstalled from kept artifacts;
- users can see the rollback limitations before an upgrade begins.

## Lifecycle Drill

`<front-end>/scripts/release/lifecycle-drill.sh` proves that users can upgrade from the
previous release and roll back to it. It runs on macOS and Linux:

1. It downloads the previous release's archive for this machine. It checks the
   archive against the release `SHA256SUMS`, then checks every file inside it.
2. It checks the candidate archive the same way. It also checks that a
   modified binary fails verification, and that the candidate binary is not
   the previous release's binary.
3. It installs the previous binary and scaffolds a sample app with it. The app
   has a server route that serves `server/data/notes.json`, a `.env` file with
   one `YON_` secret, and a git commit of its source.
4. It bundles and starts the app with the previous binary, checks that the app
   serves the stored data, and stops it with SIGTERM. Then it records the
   SHA-256 of every project file outside `dist/` and `.git/`.
5. It upgrades the binary in place, using the same staged rename as
   `install.sh`, and checks that the upgrade changed no project file.
6. It migrates the app the way a user would: `yckr --kw migrate check`, then
   `yckr --kw migrate fix --write`, with no manual edits. The fix must move the
   route to `server/controllers/` and the page's `tac.css` and `tac.js` out of
   `client/pages/`. Then it bundles and serves the app with the cache and
   `dist/` that the previous release left.
7. It rolls back by downloading the previous archive again and installing its
   binary. It reverts the migration's source changes with `git checkout` and
   `git clean`. Then it bundles and serves the app with the cache and `dist/`
   that the candidate left.
8. It uninstalls and checks that nothing is left behind.

Every installed binary must match its archive byte for byte. The data and
config files (`server/data/notes.json`, `.env` and `package.json`) must be
unchanged after the migration and after each run. After the rollback, every
project file must match what the previous release had.

The drill marks each step with `=== <step> <UTC time>` and
`=== <step> rc=<code>`. It writes `lifecycle-drill.log`, one `start-*.log`
for each server run, `project.sums` and `kept.sums` to `--log-dir`. By
default that is `$LOG_ROOT/<front-end>/lifecycle-drill-<UTC time>`. Without
`$LOG_ROOT`, it uses the runner's or the system's temp folder.

Run it in these two places:

- **Before the release PR:** the release session runs it on the release tip.
  First it builds the candidate with `<front-end>/scripts/release/build-artifact.sh`.

  ```sh
  CARGO_TARGET_DIR=<build folder> <front-end>/scripts/release/build-artifact.sh <out>
  <front-end>/scripts/release/lifecycle-drill.sh --from 26.46.02 --candidate <out>/tachyon-<version>-<arch>-<os>.tar.gz
  ```

- **In `rust-ci.yml`:** the `release-lifecycle` job runs it with no
  arguments. Then the drill builds the candidate twice and checks that the
  two archives are identical.

`yckr --kw --k start` refuses to serve server handlers on a host that cannot confine their
egress (KY2113, ADR 0113), such as Linux without Landlock. When that happens,
the drill logs the refusal and starts the server again with only the outgoing
request guard. That run needs two settings: `egress.enforcement` set to
`proxy` in the sample project's `server/application.json`, and
`kyckr serve --egress-floor proxy`. The variable `YON_EGRESS_ENFORCEMENT` is
no longer read. Each run logs which enforcement it used.

`--from` defaults to the latest published release. The drill needs `node` 24.5 or later on `PATH` for the sample app's
route, and `bun`, because `yckr --kw --k start` runs the sample app's JavaScript with Bun
(KY2112 when it is missing). Every job that runs the drill installs both at the
pinned versions. The drill also needs `git` to revert the migration.

The drill does not cover Windows. `publish.yml` does not run the drill: a
KYCKR release ships no installer or archive.

### Rolling Back an Install

To put back a previous KYCKR release, run the installer from the tag of that
release. It installs that version over the current one:

```sh
curl -fsSL https://raw.githubusercontent.com/d31ma/KYCKR/v<version>/install.sh | sh
```

Two settings change what the installers do. `KYCKR_BASE_URL` is the address of
the folder that holds the release files. `KYCKR_INSTALL_DIR` is the folder that
gets the program.

Rolling back the binary does not roll back source changes. If you ran
`yckr --kw migrate fix --write` after the upgrade, revert those source changes, for
example with `git checkout`, before you run the older binary.
