# ADR 0170: Outgoing Calls Use https Unless the Host Is Marked Local

- Status: Accepted
- Date: 2026-12-23
- Amends: [ADR 0068](0068-safety-rules-are-build-errors.md),
  [ADR 0094](0094-local-host-names-and-host-validation.md) and
  [ADR 0157](0157-a-marked-run-time-entry-may-reach-loopback-or-a-lan-address.md)
  (its two points under "Not decided here")
- Requested by: KYCKR story "Stricter rules for outgoing hosts"
  (KY-HOSTS3 and KY-HOSTS4)

## Context

The outgoing request guard checked the host, the port and the address, but
not the form of the call. A handler could send plain http to any listed
host, so a request could cross the internet in clear text. A listed IP
address and a marked run-time entry could also reach the link-local range
`169.254.0.0/16`, where cloud providers put their metadata services. Only
the known metadata addresses were refused there.

## Decision

1. **Clear text goes only to a marked local host.** The guard carries clear
   text only when both are true:
   - the configuration marks the host as local. The marks are: a localhost
     name or an IP address in `outgoing.hosts`, a name in
     `outgoing.private`, and a run-time entry with `"local": true`;
   - the address that the guard connects to is not public.

   So a marked name whose DNS answer is a public address gets no clear
   text. A run-time entry that is only inside the group's `networks` has no
   mark, so it needs https.
2. **Both request forms follow the rule.** An `http://` request gets `403`
   before any connection to the service. In a `CONNECT` tunnel to an address
   that rule 1 does not cover, the first bytes must be a TLS ClientHello.
   Otherwise the guard sends nothing to the service, answers `403` inside
   the tunnel and closes it. A client that sends nothing for 10 seconds gets
   the same answer.
3. **`169.254.0.0/16` is always refused.** The guard drops these addresses,
   and their IPv4-mapped IPv6 forms, after name lookup and for every kind of
   entry: an IP address in `outgoing.hosts`, a name, a run-time entry and a
   tried host. A run-time list that names such an address is refused with
   `KY2221`. There is no setting that opens the range.
4. **Redirects.** The handler's client sends each hop as a new request, so
   rules 1 to 3 apply to each hop.
5. **The log.** A call that rule 1 refuses writes `handler.egress_refused`
   with the reason `clear_text`.

## Consequences

- An application that calls `http://` on a public host gets `403` and must
  use `https://`. There is no setting that allows it.
- An application whose run-time entries use plain http inside the group's
  `networks` must set `"local": true` on the group and on each such entry.
- A tunnel to a public host must start with TLS. A protocol that starts in
  clear text and changes to TLS later (such as SMTP with STARTTLS) is
  refused; use the port of the service that starts with TLS.
- A saved run-time list that holds a marked `169.254` address stops the
  start with `KY2220`. Remove the entry from the file.
- A service on `169.254.0.0/16`, such as a cloud metadata service, cannot be
  reached from a handler, also when its address is in `outgoing.hosts`.

## Limits

- The guard does not check the certificate or the server name inside TLS.
  The handler's client does that.
- The IPv6 link-local range `fe80::/10` does not change: a marked run-time
  entry or a listed IP address may still reach it.
- `kyckr handler invoke` runs no guard, as before.
