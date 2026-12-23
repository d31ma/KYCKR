# Support

## Current State

KYCKR is not released yet. It comes with no promise about compatibility,
uptime, security support or production use. No platform is marked as
supported.

[`docs/CUTOVER.md`](docs/CUTOVER.md) lists the release gates and which of them
have passed.
[`docs/SUPPORT_TIERS.md`](docs/SUPPORT_TIERS.md) records each target's tier
and the evidence a target needs before promotion.
[`docs/PROJECT_PLAN.md`](docs/PROJECT_PLAN.md) has the plan.

## Where to Ask

Use:

- [GitHub issues](https://github.com/d31ma/KYCKR/issues) for bugs that you can
  reproduce, for feature proposals and for questions;
- private vulnerability reporting for security problems
  ([SECURITY.md](SECURITY.md)).

When you open an issue, include:

- the output of `kyckr --version` and the commit;
- the operating system and architecture;
- the versions of the toolchains that matter;
- the smallest reproduction;
- the actual result and the expected result;
- diagnostics with private data removed.

Platform status uses only the words defined in `docs/SUPPORT_TIERS.md`. Do not
describe a platform as supported when it is listed as buildable or
simulator-tested.
