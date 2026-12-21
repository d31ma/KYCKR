# ADR 0156: Handlers Share Named Locks Held by the Server

- Status: Accepted
- Date: 2026-12-21
- Builds on: [ADR 0111](0111-yon-keeps-handler-processes-warm-by-default.md)
  (warm handler processes)
- Requested by: the President, 2026-12-21 (KYCKR brief, item 5, KY-STATE1)

## Context

An application keeps small JSON files, for example accounts, shares and
settings. A route reads one file, changes it, and writes it back. With warm
processes (ADR 0111) several handler processes run the same route at the
same time. Two of them can read the same old file, and the second write
then removes the first change.

The test `warm_shared_file::warm_go_processes_lose_writes_to_one_file_without_a_lock`
proves this on develop: 24 requests at once to a warm Go route that adds
one to a count in a JSON file, served by at least 3 processes, end with a
count below 24.

## Options

1. **Use KYCKR storage.** The `DataSource` binding gives document commands
   (`findById`, `insert`, `patch`, `deleteById`, `scroll`). `patch` merges
   fields, but it has no condition and no version check. A handler that
   reads a value, computes a new one and patches it back still loses
   writes. Storage also needs a configured store, while the application
   wants to keep plain files. So storage does not fit this need today. A
   conditional patch would be a storage feature of its own, for one store
   at a time.
2. **A named lock held by the server.** The handler asks the server for a
   lock by name over the resource endpoint it already uses for storage and
   topics. The server keeps the lock for the request. Every handler
   language reaches it with one small call, and the hard parts (waiting,
   fairness, release on death) live once, in Rust.
3. **An operating-system file lock in each prelude.** `flock` or
   `LockFileEx` plus write-to-temp-and-rename. It works across processes
   on one machine, and even across servers that share a local disk. But it
   is subtle code repeated in every language prelude. `flock` is not
   reliable on network mounts (NFS and SMB may ignore it or lock only on
   one client). On Windows a locked file cannot be renamed over or opened
   by others, so the rename step needs a separate lock file. A process
   that dies releases its file lock, which is good, but a lock held by a
   stuck process has no time limit.

## Decision

KYCKR takes option 2.

- A handler holds a lock with `{"operation":"lock","action":"hold","name":N}`
  and frees it with `"action":"release"`. The answer is `{"held":true}`
  or `{"held":false}`. `waitMs` limits the wait; without it the handler
  waits until its route deadline.
- Locks are fair: waiters get the lock in the order they asked.
- **A lock belongs to one request.** It is freed when the handler releases
  it, when the request ends, when the handler process dies, and at the
  route deadline at the latest. So a dead or stuck handler never blocks
  others for longer than its own route deadline; a handler that exits
  frees its lock at once.
- Holding a name the request already holds answers `true` at once. A
  request holds at most 16 names; a name has 1 to 128 bytes; a server
  keeps at most 4096 names in use. A refused command fails the call.
- The server binds the resource endpoint for a handler whose source uses
  `NamedLock`, the same name in every language prelude.
- Go first: the prelude gives `NamedLock{}.Hold(name, work)`, which
  returns `YonLockBusyError` when the lock was not free in time.
- The lock only orders writers. To keep a reader from ever seeing a
  half-written file, a writer writes a temporary file in the same folder
  and renames it over the old one, and a reader that needs a value that
  goes with a later write reads under the same lock.

## Consequences

- Locks are inside one server process. Two servers, or two machines, that
  share one folder do not share locks; such an application needs a real
  store with conditional writes.
- Other preludes add the same `NamedLock` with one hold call and one
  release call each. Until they do, those languages can send the command
  through their raw resource call.
- Rename is atomic on one local file system on macOS and Linux. On
  Windows, Go's `os.Rename` replaces the file with `MoveFileEx`, which is
  atomic on NTFS for files in one folder. On network mounts the rename may
  not be atomic for readers on other clients.

## Evidence

- `crates/kyckr/tests/it/warm_shared_file.rs`: the lost write without a
  lock; 24 of 24 writes with `NamedLock` across at least 3 warm Go
  processes, with every reader seeing whole JSON; a handler that dies
  holding the lock frees it at once.
