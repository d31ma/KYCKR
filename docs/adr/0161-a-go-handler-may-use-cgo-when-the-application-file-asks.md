# ADR 0161: A Go Handler May Use cgo When the Application File Asks

- Status: Accepted
- Date: 2026-12-21
- Requested by: the President, 2026-12-21 (KY-CGO1, hub decision)

## Context

A Go handler reaches a C library only through cgo (`import "C"`). The Go
handler build set `CGO_ENABLED=0`
(`crates/kyckr-handler/src/handler/source/go.rs`, the `ENVIRONMENT` list).
With cgo off, the Go tool leaves out every file that imports `"C"`. A
package whose only files import `"C"` then has no files, and the build
stops. KYCKR showed this as the generic `YC2004` "Handler failed to
compile" text, which did not say why.

The hub decided: allow cgo as an explicit opt-in, and do not build a
password check or any other C binding into KYCKR. The app's own code owns
what its C code does.

## Decision

1. **The property.** `yon.handlers.go.cgo` in `server/application.json`,
   `true` or `false`, `false` unless set. It sits beside
   `yon.handlers.isolation`. It is a property, never an environment
   variable. Any other value stops the build with `KY1378`.
2. **Off by default.** A tree without the property builds exactly as
   before (`CGO_ENABLED=0`). A Go source of the handler build (the handler,
   its models, shared code or the native module under `server/packages`)
   with a line that starts with `import "C"` stops with `KY1378`. The
   message names the file and the property.
3. **On.** The build sets `CGO_ENABLED=1` and `CC` to the system C
   compiler: the first of `/usr/bin/cc`, `/usr/bin/clang`, `/usr/bin/gcc`
   (not on Windows), then `cc`, `clang`, `gcc` on `PATH`. The system path
   comes first, so a toolchain clang without a macOS SDK earlier on `PATH`
   is not used. With no compiler, the build stops with `KY1379`, which
   says what to install.
4. **No flags from outside.** The build removes `CC`, `CXX`, `CGO_CFLAGS`,
   `CGO_CPPFLAGS`, `CGO_CXXFLAGS`, `CGO_FFLAGS`, `CGO_LDFLAGS` and
   `PKG_CONFIG` from the compiler's environment, with cgo on or off.
   Nothing from a request reaches the build. `#cgo` lines in the app's own
   source are the app's own choice.
5. **The build key.** The cached handler binary's digest includes the cgo
   switch, so turning it on or off rebuilds the handler.
6. **Every command.** The setting is read where every handler build
   resolves a Go handler (`language` in `handler/source.rs`), so `serve`,
   `start`, warm mode, process mode and release builds treat it the same.
   KYCKR builds Go handlers only for the host (it removes `GOOS` and
   `GOARCH`), so there is no cross build with cgo to refuse. A Linux image
   runs the build inside Linux, where the same rule applies.

## What still holds for C code

| Guard | Holds | Why |
| --- | --- | --- |
| Egress guard, `os` enforcement | Yes | `sandbox-exec` on macOS, Landlock and a seccomp socket filter on Linux act on the whole process, C calls included. Only the loopback proxy is reachable, and it checks the host. |
| Egress guard, `proxy` mode or an OS without the guard | No | Only the Go prelude's proxy setting routes traffic. C sockets go around it. |
| Outgoing hosts | Only through the OS guard | The host check runs in the proxy. C code that does not use the proxy is stopped only by the OS guard. |
| Handler environment allowlist | Yes | The environment is cleared before the process starts. |
| Time limit, process group kill, output limits | Yes | The supervisor acts on the process from outside. |
| File access | No limit, as for plain Go | No handler file sandbox exists. C code can read what the server user can read. |
| Memory | No limit, as for plain Go | No memory limit exists outside Firecracker, and Firecracker refuses Go. |
| Warm mode | No isolation between requests | C globals and leaked memory stay in the warm process. Use process mode to start fresh per request. |

## Consequences

- Turning cgo on gives C code the handler's rights. KYCKR's in-language
  checks do not see inside C code. Set the egress guard to `os`
  enforcement when cgo is on.
- The proxy-only outgoing rule does not hold for C code.
- `kyckr test` does not compile Go handlers yet, so a `KY1378` or `KY1379`
  failure shows only in `serve` and `start`. Ticket KY-TEST-COMPILES
  makes the test command build Go handlers through the same path.
- cgo on Windows is not tested.
