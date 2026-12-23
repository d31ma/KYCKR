# Security Policy

## Reporting a Vulnerability

Use GitHub's private vulnerability reporting:

1. Open the [Security tab](https://github.com/d31ma/KYCKR/security) of this
   repository.
2. Choose **Report a vulnerability** and fill in the form.

Only you and the maintainers can read the report. Do not open a public issue, discussion or pull request that
contains any of these:

- a vulnerability that is not fixed yet;
- an exploit;
- a secret;
- private user data.

Include in your report:

- the affected commit;
- the affected target and configuration;
- the smallest reproduction or proof;
- the impact you expect;
- any workarounds you know;
- whether you think someone is already exploiting it.

When a report is complete, the maintainers will:

1. confirm that they received it;
2. set up a private channel to work with you;
3. find out which versions are affected;
4. tell you their plan to fix and disclose the problem.

The project does not promise a response time yet.

## Supported Versions

KYCKR is not released yet, so there is no supported version. Security fixes go
into the `develop` branch. Use its newest commit.
[`docs/SUPPORT_TIERS.md`](docs/SUPPORT_TIERS.md) lists the evidence that a
platform needs before the project calls it supported.

## Security Update Policy

- Critical fixes come before feature work.
- The project never replaces a release artifact without telling anyone.
- A corrected release gets a new version that never changes, and new
  provenance (a record of how it was built).
- The project can remove or lower the tier of a vulnerable target on its own,
  without changing other targets.
- The project documents a workaround only if it fails safely (it fails closed)
  and does not create a larger vulnerability.

## Scope

The threat model is [`docs/THREAT_MODEL.md`](docs/THREAT_MODEL.md). These areas are especially
sensitive:

- parsers;
- keeping file access inside allowed folders (filesystem containment);
- handler supervision;
- outgoing network access of handlers;
- managed storage;
- route access rules;
- CI (continuous integration);
- signing.
