# ADR 0157: A Marked Run-Time Entry May Reach Loopback or a LAN Address

- Status: Accepted
- Date: 2026-12-21
- Amends: [ADR 0149](0149-a-marked-route-changes-outgoing-hosts-in-a-declared-group.md)
  (run-time outgoing hosts in a declared group)
- Requested by: the President, 2026-12-21 (KYCKR brief, item 8, KY-HOSTS2)

## Context

ADR 0149 lets an admin route change the outgoing hosts of one declared
group while the server runs. An entry is a host and a port. The port must
be one of the group's `ports` (default `[443]`). A private address is
allowed only inside the group's `networks`, and that rule covers every
entry of the group. Loopback is always refused.

An application that talks to S3-compatible buckets needs more. An admin
adds a bucket host while the server runs. Some buckets run on the same
machine (loopback) or on a LAN address, on a port such as 9000.

What develop allowed before this change (checked with tests):

- a port other than 443: yes, if the group lists it in `ports`;
- a LAN address: yes, but only through the group-wide `networks`, so any
  entry whose name resolves into that range is let through;
- a loopback address: never, for any entry.

## Decision

1. **An entry is a host, a port and an optional mark.** The admin route
   answers `[{"host": "files.example.net", "port": 9000, "local": true}]`.
   `local` is a JSON boolean; any other type refuses the whole list (422,
   `KY2221`).
2. **The group must allow marks.** The group in
   `server/application.json` sets `"local": true`. Without it, a marked
   entry is refused. So the operator still declares, before the build,
   which group may hold local entries, and the group still has a `most`
   cap (1 to 256) and still needs `--allow-runtime-hosts`. The rule of
   ADR 0068 holds: outgoing calls go only to hosts declared in
   configuration.
3. **The mark belongs to one entry.** A marked entry may reach loopback,
   private, link-local and other non-public addresses. An unmarked entry
   keeps the ADR 0149 rules (public, or inside `networks`). A mark on one
   entry never opens another entry.
4. **Metadata addresses are always refused,** even when marked:
   `169.254.169.254`, `169.254.170.2`, `100.100.100.200`, `fd00:ec2::254`,
   and their IPv4-mapped IPv6 forms. The unspecified addresses (`0.0.0.0`,
   `::`) and multicast are refused too.
5. **The check runs on the address actually connected to.** The guard
   resolves the name at connect time and keeps only the addresses that
   the entry allows; it connects only to those. So a name that resolves
   to loopback, or changes its answer between the change and the call
   (DNS rebinding), is refused unless that exact entry is marked.
6. **Normal forms before the compare.** Host names are compared in lower
   case and without one trailing dot. Addresses are compared in canonical
   form (an IPv4-mapped IPv6 address counts as its IPv4 address). A host
   written as a number (`2130706433`, `127.1`), in octal (`0177.0.0.1`)
   or in hex (`0x7f000001`) is not a host name and is refused, marked or
   not.
7. **Redirects are checked per hop.** The guard is a forward proxy: the
   handler's client sends each hop as a new request, and each one goes
   through rules 3 to 6.
8. **Who may change the list** stays as in ADR 0149: a route with
   `@ChangesOutgoingHosts` and `@Allow` with a role. Every change writes
   one `handler.outgoing_hosts_changed` line with the caller's name, the
   group, and the added and removed entries with their mark. It holds no
   secret: an entry is only a host, a port and a mark.
9. **The saved file** keeps each entry as `[host, port, local]`. A file
   written before this change (`[host, port]`) still opens, with no mark.
   At start, a marked entry in a group without `"local": true` stops the
   server (`KY2220`).

## Not decided here

> Amended on 2026-12-23 by [ADR 0170](0170-outgoing-calls-use-https-unless-the-host-is-marked-local.md):
> only a marked entry may use plain http, and all of `169.254.0.0/16` is
> refused. The two points below describe the state before it.

- **The scheme.** An entry does not name a scheme, and this decision
  keeps today's behaviour. The guard takes two forms for a run-time
  entry, with the same check: an absolute-form `http://` request, which
  it forwards in clear text (port 80 when none is given), and a
  `CONNECT` tunnel, whose bytes it relays without reading them. So plain
  http works today for every entry whose port is in the group's `ports`.
  The rule "https only by default; plain http only for an entry marked
  for it and also marked local; never plain http to a public address"
  changes behaviour that is already on develop, and it needs the guard
  to check for a TLS ClientHello inside tunnels. It is left for a later
  slice (KY-HOSTS3).
- **The whole link-local range.** A marked entry may name a link-local
  address other than the metadata addresses above. Refusing all of
  `169.254.0.0/16` (and `fe80::/10`) for marked entries too is left for a
  later slice (KY-HOSTS4).
- Name entries with a local mark still use the system resolver. A
  resolver that the attacker controls can only point a marked name to a
  non-metadata address, which the admin already allowed by marking it.

## Consequences

- An admin can add a bucket on `127.0.0.1:9000` or `192.168.1.20:9000`
  while the server runs, one exact entry at a time.
- A host name with a trailing dot that ADR 0149 refused is now accepted
  as the same name without the dot.
- What the application should do itself: keep its own admin screen and
  its own record of why a bucket was added. KYCKR only stores the
  allowed list and enforces it.
