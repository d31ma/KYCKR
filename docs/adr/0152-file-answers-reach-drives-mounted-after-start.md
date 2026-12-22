# ADR 0152: File Answers Reach Drives Mounted After Start

- Status: Accepted
- Date: 2026-12-21
- Amends: the file answers of `docs/RAW_AND_FILE_ANSWERS.md`
  (`@FileAnswer` and `handlers.files`)
- Requested by: the President, 2026-12-21 (KYCKR item 2, KY-ROOTS1)

## Context

A file server must send files, with byte ranges, from drives that are
mounted while the server runs: a USB drive under `/Volumes`, or a network
share. Before this ADR, `handlers.files.<name>.folder` had to name a
folder that existed when the server started.

The two choices were:

- (a) a `handlers.files` entry names an allowed parent, and the method
  returns a path under it;
- (b) the method returns an absolute path, and KYCKR checks it against an
  allow list of roots.

A check on develop (commit f7fe8dc4) showed that (a) already works when
the parent exists at start: a folder named `/Volumes` opens again for each
request, so a drive mounted later under it is served. Only a folder that
does not exist at start (the drive itself, for example `/Volumes/Photos`)
stopped the server with KY2211.

## Decision

1. **We pick (a), and keep relative paths.** The method returns a path
   relative to the named folder. An absolute path is still refused (404).
   (b) is refused: it moves the root check into every answer, and one
   wrong allow list entry gives the whole disk.
2. **A parent that exists at start** (for example `/Volumes`) needs no new
   setting. A drive mounted under it later is served.
3. **A folder that may be missing at start** is marked
   `"mountlater": true`. The server then starts without it. Until it
   exists, every request gets 404. If it exists at start, it must still be
   a real folder and not a link (KY2211). Without `mountlater` a missing
   folder still stops the start, so a typing mistake is not hidden.
4. **The checks, at every request, in this order:**
   - The path text is checked first (unchanged): no empty, `.` or `..`
     part, no absolute path, no backslash, colon or zero byte, no Windows
     device name, no part that ends with a dot or a space.
   - The named folder is opened as a directory handle. For a
     `mountlater` folder on Unix it is opened with
     `O_DIRECTORY | O_NOFOLLOW`, so a link put in its place after start is
     refused. A folder without `mountlater` is opened as before, so
     working applications do not change.
   - `O_NOFOLLOW` guards only the last part of the folder path. The parts
     before it (for example `/Volumes`) come from the operator's own
     configuration and are resolved by the system as usual; the operator
     owns them and keeps them writable only by trusted accounts. The
     start check refuses a folder that is itself a link.
   - The file is opened relative to that handle with `cap-std`, which
     resolves each part beneath the handle. A link (relative or absolute)
     or a `..` that leads out is refused by the open itself. There is no
     gap between a check and the open: the open is the check.
   - The opened file is inspected, not the path again. Only a regular
     file is sent. Folders, devices, sockets and pipes get 404 (the open
     uses `O_NONBLOCK`, so a pipe cannot hang it).
   - A mount point under the folder is crossed: that is the purpose of
     this ADR. A drive mounted inside the folder belongs to it.
5. **A file that goes away.** On Unix a file removed during a send keeps
   its open handle, so the send ends with the length it promised. A read
   error (a drive pulled out) ends the answer body with an error, and the
   connection closes; it never waits for bytes that will not come. A hard
   network mount can block a read inside the system; operators use soft
   or interruptible mounts for such shares.
6. **Hidden system folders** get no special rule. KYCKR does not read file
   names for meaning. Names that start with a dot are served if the method
   returns them; the method decides what a user may ask for. The macOS
   link `/Volumes/Macintosh HD` leads to `/` and is refused by the link
   rule.
7. **It is a property.** `mountlater` is a property of
   `server/application.json`, as the other `handlers.files` keys. There
   is no environment variable and no other name for it.

## Consequences

- A file server serves `/Volumes` (rule 2) or one drive (rule 3) with
  ranges, ETags and `HEAD`, as for fixed folders.
- `@FileAnswer` and fixed folders do not change.
- With rule 2, every drive mounted under the parent can be reached. An
  application that must limit a user to some drives checks the first
  path part in its method.
- On Windows, `O_NOFOLLOW` does not exist: the folder is opened as
  before, and a junction put in place of a `mountlater` folder is not
  refused by KYCKR. Drive letters and UNC paths for `mountlater` must be
  checked on Windows before support is claimed there.
