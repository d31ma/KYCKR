# ADR 0164: A Marked Route Tries a New Outgoing Host in Its Own Request

- Status: Accepted
- Date: 2026-12-22
- Amends: [ADR 0149](0149-a-marked-route-changes-outgoing-hosts-in-a-declared-group.md)
  (run-time outgoing hosts in a declared group) and
  [ADR 0157](0157-a-marked-run-time-entry-may-reach-loopback-or-a-lan-address.md)
  (local entries)
- Requested by: the hub, 2026-12-22 (KY-HOSTS5, item A)

## Context

A route with `@ChangesOutgoingHosts` answers the new list, and the server
puts the list in force only after the route answered with success. So the
route cannot call a host that it is adding. An application that connects a
storage bucket must check the bucket (`HEAD`, then create it) before it
saves it. Today it has to save the host first and check it in a second
request, and a wrong host stays in the list until someone removes it.

The first idea was to open the host for the whole server while the route
runs. That is not safe. The guard is one local proxy for every handler
process, and a normal connection does not say which request it belongs to.
Every other handler could then reach a host that nobody has accepted.

## Decision

1. **A trial gives an HTTP client, not an open host.** In Go,
   `OutgoingHosts{}.Try(group, host, port)` returns an `*http.Client`.
   `OutgoingHosts{}.TryLocal(group, host, port)` does the same for an entry
   that would carry `"local": true`. Only this client reaches the host.
   Every other client, in the same process too, still gets 403.
2. **One credential for one request.** The server makes a random 256-bit
   credential for the request, and the client sends it to the guard in
   `Proxy-Authorization`. The guard looks the credential up by its SHA-256
   hash, takes only one such header, and never sends the header on to the
   host.
3. **Only a marked route.** The server gives a trial only to the method
   with `@ChangesOutgoingHosts("<group>")`, after the access verdict let the
   caller in. The method can try hosts of that one group. Middleware, the
   identity provider and every other route get a refusal.
4. **The rules of the final list.** The tried hosts of one request are
   checked together, as if they were the new list: exact names, the group's
   `ports`, `networks`, `local` and `most`. The guard checks the address it
   connects to after the name lookup, as for a saved entry. Metadata
   addresses are always refused.
5. **The end of the request ends the trial.** When the handler has answered,
   failed or been stopped, the server removes the credential and closes the
   connections that still use it. This happens before the server reads the
   new list from the answer.
6. **A trial changes nothing.** The list and its file stay as they are. The
   host stays reachable only when the route then answers with success and a
   list that holds it. An error answer or a refused list (422) leaves the old
   list in force.
7. **Record.** Each accepted trial writes one `handler.outgoing_host_tried`
   line with the request id, the group and the entry. It never holds the
   credential.

## Threat model

| Threat | Answer |
| --- | --- |
| A caller uses the route to look around the private network (server-side request forgery). | The trial takes the same entries as the final list, so it reaches nothing that this caller could not already add. The route still needs `@Allow` with a role, and the operator still names the group. |
| A tried name resolves to loopback or a metadata address, or changes its answer (DNS rebinding). | The guard looks the name up itself, checks each address and connects only to an address that passed. |
| The tried host answers with a redirect to an inner address. | The client sends the next hop to the guard as a new request. The guard refuses a host that this request did not try. |
| Another request, or another route in the same warm process, uses the tried host. | Without the credential the guard answers 403. The credential ends with its request. |
| The credential leaks, for example into a log. | It works only until the request ends, only for the hosts that this request tried, and only from a process that can reach the guard on loopback. The guard does not pass it to the host. |
| A goroutine keeps a connection after the route answered. | The server closes the open trial connections at the end of the request. |
| A route tries very many hosts, such as a port scan. | One request tries at most `most` different entries, and only on the ports of the group. |
| A trial is used to put a host in the list. | A trial never writes the list. Only the answer does, with the checks of ADR 0149. |

A route can still tell its caller whether a host answered. That is the
purpose of a trial, and it is why the route needs a role.

## Limits

- The Go prelude has this call today. Handlers in other languages get it in
  a later slice; the server part does not depend on the language.
- `kyckr test` runs a test unit without the server, so `Try` returns an
  `OutgoingHostRefusedError` there.
- `OutgoingHosts` and `OutgoingHostRefusedError` are now names of the Go
  prelude. A Go application that has its own type with one of these names
  must rename it.

## Consequences

- An application checks a new host and saves it in one request, and a host
  that fails the check never enters the list.
- The network guard now reads one more header. A request without it follows
  the same path as before.
- Tests: `host_trial_tests.rs` (the guard and the rules) and
  `outgoing_host_trial.rs` (a Go route on a real server).
