# ADR 0168: A Scheduled Worker Changes the Outgoing Hosts of a Group

- Status: Accepted
- Date: 2026-12-22
- Amends: [ADR 0149](0149-a-marked-route-changes-outgoing-hosts-in-a-declared-group.md)
  (rule 3, who may change the list)
- Requested by: the hub, 2026-12-22 (KY-HOSTS5, item C)

## Context

Only a route could change a run-time group. An application that keeps the
list in its own store wants a worker to bring the group up to date, for
example after a restart or when another server changed the store.

## Decision

1. **The marker is a setting of `@Schedule`.**
   `@Schedule({"fixedDelaySeconds":60,"changesOutgoingHosts":"buckets"})`
   on the worker class. The worker's `POST` returns the full new list.
2. **The same checks as a route.** The group must be declared in
   `outgoing.runtime` and allowed with `--allow-runtime-hosts`, or the
   server does not start (`KY2220`). The list goes through the same check
   (`KY2221`), the same file and the same log line. The caller in the log
   line is `worker` and the worker's path.
3. **No role.** No request starts a worker, so there is no caller to check.
   The project's own code and its schedule decide when it runs.
4. **What leaves the list as it is.** An answer other than 200 to 299, a
   refused list, and `null` or an empty body. `null` means "nothing to
   change". An empty list `[]` removes every host.
5. **A marked worker may try a host first,** as in
   [ADR 0165](0165-a-marked-route-tries-a-new-outgoing-host-in-its-own-request.md).

## Consequences

- A route and a worker can change the same group. Each change replaces the
  whole list, so the last one wins. A `NamedLock` around "read the store and
  build the list" makes an old list unlikely, but not impossible: the lock
  ends with the handler, and the server puts the list in force just after
  that. The next run of the worker corrects such a list.
