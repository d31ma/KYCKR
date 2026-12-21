# ADR 0149: A Marked Route Changes Outgoing Hosts in a Declared Group

- Status: Accepted
- Date: 2026-12-21
- Amends: [ADR 0068](0068-safety-rules-are-build-errors.md) (rule 4,
  outgoing requests go only to declared hosts),
  [ADR 0094](0094-local-host-names-and-host-validation.md) (private
  networks) and
  [ADR 0113](0113-the-operating-system-confines-handler-egress.md) (the
  guard is the one door out)
- Requested by: the President, 2026-12-19 (KYCKR slice 22, KY-HOST3)

## Context

ADR 0068 says that handlers send requests only to hosts that the
configuration declares. Some applications must reach hosts that are only
known while the server runs, for example a storage bucket that a user
connects. They cannot list such a host in `server/application.json`
before the build.

A list that a user can change is a risk: a user could add an address
inside a private network, and the server would then call it for the user
(server-side request forgery).

The President decided on 2026-12-19: "Yes, in a declared group
(Recommended)" and "Only named networks (Recommended)".

## Decision

1. **Off by default, two keys.** The project declares a group in
   `outgoing.runtime.<group>` (`ports`, `most`, `networks`, `file`). The
   operator also names the group with
   `kyckr serve --allow-runtime-hosts <group>`. Without both, the server
   does not start (`KY2220`).
2. **One group for now.** More than one allowed group stops the start
   (`KY2220`). Merging several groups is later work.
3. **Who may change the list.** Only a route method with
   `@ChangesOutgoingHosts("<group>")` and `@Allow` with a role. YCKR
   refuses `@Public` and `@SignedIn` at build time, and the server checks
   it again at start (`KY2220`). The route must name the allowed group;
   another name stops the start (`KY2220`). The change happens only after
   the route's access verdict allowed the caller and the handler answered
   with success. A caller without the role gets 403 and nothing changes.
4. **What may be added.** The handler answer is the full new list: models
   with `host` and `port`. Each entry is one exact host name (no wildcard,
   no localhost name) or an IP address inside the group's `networks`,
   with a port of the group, and the list fits `most`. Otherwise the
   server answers 422 with `KY2221` and nothing changes. A change never
   widens the group's rules.
5. **Never.** Loopback, link-local (`169.254.169.254` included) and the
   metadata addresses stay refused, at each connection, after DNS, with
   the guard of ADR 0113. Private addresses are refused unless they are
   inside a network that the group names, and the names follow the ranges
   of ADR 0094's amendment of 2026-11-11.
6. **Record.** Each change writes one log line with the time, the caller
   (the identity's `user`, `id` or `name`, never other identity fields),
   the group, and the hosts added and removed. No secrets.
7. **State file.** The server alone writes the group's file, inside the
   project, in one step. The start reads it again and a bad file stops the
   start (`KY2220`).

The `@ChangesOutgoingHosts` start refusal of slice 21 (`KY2214`) is
removed. The other unserved markers keep it.

## Consequences

- ADR 0068 rule 4 now reads: outgoing requests go only to declared hosts,
  or to the hosts of a declared and operator-allowed run-time group.
- ADR 0094: a run-time group reaches a private address only inside its
  named networks.
- ADR 0113: the guard reads the run-time list on each connection; a
  removed host is closed when the list changes.
- An operator who does not pass the flag keeps today's behaviour.
