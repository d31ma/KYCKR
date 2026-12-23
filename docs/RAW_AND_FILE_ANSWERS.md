# Raw and file answers

Most server methods return a model, and KYCKR writes it as JSON. A method can
also send any other text, with its own status and its own headers. Use this for
XML, HTML, CSV or plain text.

A text answer goes through the handler as one message, so the size limits
below apply. To send a large file or binary data, use a file answer (see
"File answers" below).

## How to send text

Return the native HTTP response of your language
([ADR 0062](adr/0062-yon-uses-native-http-types.md)). No extra marker is needed.

| Language | Answer |
| --- | --- |
| JavaScript, TypeScript | `new Response(body, { status, headers })` |
| Python | `(HTTPStatus.NOT_FOUND, headers, body)` |
| Ruby | `[404, headers, [body]]` |
| Lua | `{ 404, headers, body }` |
| PHP | `http_response_code(404)`, `header(...)` and `echo` |
| Java, Groovy, Kotlin | Write on the `HttpExchange` parameter |
| C#, F# | `HttpResponseMessage` with a `StringContent` |
| C++ | `HttpResponseMessage` with a `StringContent` |
| Rust | `http::Response<Vec<u8>>` |
| Dart | `Response(404, body: body, headers: headers)` from `package:shelf` |
| Go | `*http.Response` |

KYCKR sends the text unchanged. It does not escape it, format it or add a line
at the end. Each of the 15 languages has a test for this in
`crates/kyckr/tests/it/raw_answers.rs`.

## Example: an S3 error answer

A whole S3-like server is in [S3_LIKE_EXAMPLE.md](S3_LIKE_EXAMPLE.md).

An S3 client expects an XML body when an object does not exist.

JavaScript:

```js
@RequestRoute("/objects")
@Public
class ObjectsController {
  /** @returns {Response} */
  @GetRoute
  getObject() {
    const body = `<?xml version="1.0" encoding="UTF-8"?>
<Error><Code>NoSuchKey</Code><Message>The specified key does not exist.</Message></Error>`
    return new Response(body, {
      status: 404,
      headers: { 'content-type': 'application/xml', 'x-amz-bucket-region': 'us-east-1' },
    })
  }
}
```

Python:

```python
from http import HTTPStatus


@request_route("/objects")
@public
class ObjectsController:
    @get_route
    def get_object(self) -> tuple[HTTPStatus, dict[str, str], str]:
        headers = {"content-type": "application/xml", "x-amz-bucket-region": "us-east-1"}
        body = (
            '<?xml version="1.0" encoding="UTF-8"?>\n'
            "<Error><Code>NoSuchKey</Code>"
            "<Message>The specified key does not exist.</Message></Error>"
        )
        return (HTTPStatus.NOT_FOUND, headers, body)
```

The client receives:

```http
HTTP/1.1 404 Not Found
content-type: application/xml
x-amz-bucket-region: us-east-1

<?xml version="1.0" encoding="UTF-8"?>
<Error><Code>NoSuchKey</Code><Message>The specified key does not exist.</Message></Error>
```

This also works when an error handler declares the same status with a JSON
model: KYCKR checks only JSON error answers (see "Which error answers are
checked" in [BACKEND_ANNOTATIONS.md](BACKEND_ANNOTATIONS.md)). So set
`content-type`: a text without it counts as JSON.

KYCKR adds its own headers too, such as `cache-control` and
`content-length`. They are left out here.

When a value comes from a request, such as the object key, escape `&`, `<` and
`>` before you put it in the XML. KYCKR does not do this for you.

## How to read the raw request text

Give the method one parameter without a marker. It receives the native request
of the language, and its body is the text that the client sent. In PHP, read
`php://input` instead.

```js
@RequestRoute("/objects")
@Public
class ObjectsController {
  /**
   * @param {Request} request
   * @returns {Promise<Response>}
   */
  @PostRoute
  async postObject(request) {
    const xml = await request.text()
    return new Response(xml, { headers: { 'content-type': 'application/xml' } })
  }
}
```

## Headers

- Always set `content-type`. KYCKR never guesses it from the text. When the
  answer has no type, KYCKR sends `application/json; charset=utf-8`. Some
  native types add their own: `new Response(text)` in JavaScript sets
  `text/plain`, and `StringContent` in C# and F# adds `charset=utf-8`.
- KYCKR computes `content-length`, `transfer-encoding` and `connection`. It
  removes them from a handler answer.
- KYCKR adds `cache-control: no-store`, `x-content-type-options: nosniff`,
  `referrer-policy`, `x-frame-options` and `content-security-policy` when the
  answer does not set them.

## HEAD answers

Mark a method with `@HeadRoute` to answer `HEAD` yourself. The method sends
headers only. KYCKR keeps one `Content-Length` that the handler sends, when it
is plain digits, so a method can tell the size of a 5 GiB file without
reading it. KYCKR never sends a body for `HEAD`.

```javascript
@RequestRoute("/objects")
@Public
export class ObjectsController {
  /** @returns {Response} */
  @HeadRoute
  headObject() {
    return new Response(null, { headers: { 'content-length': '5368709120' } })
  }
}
```

A class without `@HeadRoute` answers `HEAD` with its `GET` method, as before.
`Allow` lists `HEAD` once.

## The request method for the identity class

The identity class always sees the header `yckr-request-method` with the real
method of the request: `GET`, `HEAD`, `PUT`, `DELETE` and so on. It can use it
to check a signature that covers the method, such as an S3 signature. KYCKR
removes any `yckr-request-method` header that the client sends, so the value
always comes from the server.

## File answers

A method marked `@FileAnswer("media")` returns a path. KYCKR sends the file at
that path inside the folder named `media` in `server/application.json`:

```json
{ "handlers": { "files": { "media": { "folder": "/srv/media" } } } }
```

```js
@GetRoute("/{name}") @FileAnswer("media") @Allow(Reader)
getFile(@FromPath name) { return name }
```

- The access check runs first. The handler runs next and gives back its place
  before the first byte of the file is sent.
- The file is sent in pieces of 64 KiB, so memory use does not grow with the
  file size.
- One byte range gives 206 with `Content-Range`. A range outside the file gives
  416. Several ranges give the whole file with 200.
- `ETag`, `Last-Modified`, `If-None-Match`, `If-Modified-Since` and `If-Range`
  work. A match gives 304.
- `HEAD` gives the same headers, with the real `Content-Length`, and no body.
- An empty path gives 404. A missing file, a folder, a pipe, a device, a `..`
  part, an empty or `.` part, a backslash, a zero byte or another control
  character, an absolute path, or a link that leads out of the folder also gives
  404 on every system. The server log says why; the client never sees why.
- Only when the server runs on Windows, these also give 404: a colon (and so a
  drive such as `C:`), a part that ends with a dot or a space, and a Windows
  device name such as `con.txt` or `NUL`. On macOS and Linux they are normal
  names, so `10:30 notes.txt` is served.
- The handler may return its native answer type with the path as the body.
  Its status and its own headers stay (for example `Cache-Control`). KYCKR sets
  `Content-Type`, `Content-Length` and `Content-Range` itself. The native answer
  needs no `Content-Type` of its own.
  A Go `ContentLength` or `content-length` header is ignored here, whether it
  is right or wrong: KYCKR sends the real size of the file. Leave it unset when
  you can: a set value that is not the length of the path costs a new handler
  process for the next request. When the method answers with a status outside
  200 to 299, no file is sent. The body is then a normal answer, and its length
  is checked (`KY2241`).
- Go accepts `string`, `*string`, `(string, error)`, `*http.Response` and
  `(*http.Response, error)` as the return type of a `@FileAnswer` method. A
  returned `error` sends no file: the answer comes from the `@HandlesError`
  method for that error, or is the safe 500 when there is none.
- TypeScript, Python, C#, Rust and Dart accept text or their native answer type
  from the table in "How to send text". JavaScript has no written return type to
  check. The other languages declare text. Another return type stops the build
  with YC2015, which names the accepted types.

### The file type

KYCKR sets `Content-Type` from the file name ending, from a fixed table, and
always adds `X-Content-Type-Options: nosniff`. The table has only passive types:
a browser shows them but never runs them as code in your site.

| Ending | `Content-Type` |
| --- | --- |
| `pdf` | `application/pdf` |
| `png`, `jpg`, `jpeg`, `gif`, `webp`, `avif`, `bmp`, `heic`, `tif` | `image/png`, `image/jpeg`, `image/gif`, `image/webp`, `image/avif`, `image/bmp`, `image/heic`, `image/tiff` |
| `txt`, `text`, `log`, `md`, `json` | `text/plain; charset=utf-8` |
| `csv` | `text/csv; charset=utf-8` |
| `mp4`, `m4v`, `mov`, `webm`, `ogv`, `mkv` | `video/mp4`, `video/quicktime`, `video/webm`, `video/ogg`, `video/x-matroska` |
| `mp3`, `m4a`, `aac`, `wav`, `flac`, `ogg`, `oga`, `opus` | `audio/mpeg`, `audio/mp4`, `audio/aac`, `audio/wav`, `audio/flac`, `audio/ogg` |

- The ending is read without case: `a.PDF` is a PDF. JSON is sent as plain text
  on purpose.
- Any other ending, and the active types (`html`, `htm`, `xhtml`, `svg`, `xml`,
  `js`, `mjs`, `css`, `wasm`), is sent as `application/octet-stream` with
  `Content-Disposition: attachment`, even when the root has `"inline": true`.
  The browser downloads it.
- A passive file uses `inline` when the root has `"inline": true`, else
  `attachment`.
- A handler may choose the type itself in its native answer, for example
  `image/png` for a file without an ending. KYCKR takes it only when it is in
  the same passive table. Any other type the handler sends is dropped, and the
  ending decides.
- `Range`, `HEAD`, `ETag`, `Last-Modified` and 304 answers carry the same type.
- HTML, XHTML and SVG files also get `Content-Security-Policy: sandbox`.

`"activetypes": true` on a root adds the active types to the table (and lets a
handler choose them):

```json
{ "handlers": { "files": { "site": { "folder": "/srv/site", "inline": true, "activetypes": true } } } }
```

Warning: with `activetypes`, a stored HTML, SVG or JavaScript file can run
script in your site's origin, with your users' cookies and access. Turn it on
only for a folder whose every file you trust. It is off by default.
- A route that names a folder that `handlers.files` does not name stops the
  server start with KY2211.

### Behaviour changes in this version

- A control character anywhere in the path now gives 404. Before, only the
  zero byte did.
- A handler's own `Content-Type` no longer reaches a file answer unless it is
  in the allowed table. Before, a native answer could send a stored file as
  `text/html`.
- Unknown and active types are now attachments even on an `inline` root.
- Colons, trailing dots or spaces and Windows device names are served on macOS
  and Linux.

### Drives mounted while the server runs

Name a parent folder, such as `/Volumes`, and return a path under it, such
as `Photos/2026/a.jpg`. A drive mounted under the parent after the start is
served. To name the drive itself, which may not exist at start, add
`"mountlater": true`:

```json
{ "handlers": { "files": { "photos": { "folder": "/Volumes/Photos", "mountlater": true } } } }
```

- The server starts without the folder. Until it is there, requests get 404.
- A link put in place of a `mountlater` folder gets 404. A drive mounted inside the
  folder is served.
- A file removed during a send still ends with its full length. A read error
  closes the connection.
- See ADR 0152 for every check.

## Body files

A parameter marked `@FromBodyFile` gets the full path of a file that holds the
exact bytes of the request body. Use it for bodies larger than `server.maxbody`,
and for bytes that are not UTF-8. It needs `handlers.bodyfile.folder`:

```json
{ "handlers": { "bodyfile": { "folder": "/srv/uploads", "maxbytes": 5368709120 } } }
```

```js
@PutRoute("/{name}") @Allow(Writer)
putFile(@FromPath name, @FromBodyFile file) { return { stored: file } }
```

- The access check runs first. A refused caller's body is never stored.
- The body goes to a new file with a random name, mode 0600, in a folder of
  this server run with mode 0700. Memory use does not grow with the body size.
- The handler may move (rename) the file. Put the folder on the same drive as
  the place you move it to when you can: that move takes no time. A move to
  another drive is a copy of all the bytes. Some calls copy by themselves
  (`Files.move` in Java, `shutil.move` in Python); others fail, and the handler
  must copy the file (`os.Rename` in Go, `renameSync` in Node.js). The copy
  runs inside the handler call, so its time counts (see
  [More time for a slow drive](#more-time-for-a-slow-drive)). After the answer,
  KYCKR deletes the file if it is still there: after success, a handler error,
  a time-out, a client that goes away, and a server shutdown.
- 413 over `maxbytes` or over `Content-Length`; 503 when all places
  (`mostatonce`) or the total size (`totalbytes`) are used, and during
  shutdown; 507 when the disk would keep less than `freebytes`; 408 when the
  sender stops for `idleseconds` or sends fewer than `slowestbytes` per second;
  400 for a body shorter than its `Content-Length`. Each also deletes the file.
- Other routes keep the `server.maxbody` limit.
- The server does not start (KY2210) when a route uses `@FromBodyFile` and
  `handlers.bodyfile.folder` is not set, when such a route is `@Public` and
  `handlers.bodyfile.public` is not `true`, or when `handlers.isolation.mode`
  is `firecracker` (the handler cannot read the host's files).
- After a crash, the next start removes the old run folders.
- `kyckr serve` uses the folder. `kyckr test` calls handlers directly and
  receives no request body, so it creates no body file.
- Only the property sets the folder. An old name such as
  `YON_HANDLERS_BODYFILE_FOLDER` in `.env` or in the environment changes
  nothing and gives the warning `KY2242`. See
  [Settings are properties, not environment names](APPLICATION_CONFIGURATION.md#settings-are-properties-not-environment-names).

### More time for a slow drive

Receiving the body has no total time limit; only `idleseconds` and
`slowestbytes` apply. The handler starts after the last byte, so a slow sender
holds no handler process. The handler call then has
`handlers.deadlineseconds`, at most 300 seconds. When it copies large files to
a slow drive, give its route more:

```json
{ "handlers": { "bodyfile": {
  "folder": "/srv/uploads",
  "longcalls": [ { "method": "PUT", "path": "/files/{name}", "mostseconds": 7200 } ]
} } }
```

- `mostseconds` is a whole number from 1 to 86400 (one day). It replaces
  `handlers.deadlineseconds` for this route only.
- `method` and `path` are those of the route, with the names in braces as the
  controller writes them. An entry that names no route with `@FromBodyFile`
  stops the start with `KY2210`, and the message lists the routes that have it.
- The access check and the size limits still run before the body is received.
- Long calls have their own places, so they do not slow down other routes.
  Each keeps its `mostatonce` place until it ends.
- The client gets no byte during the copy. Give a proxy in front of the server
  a time limit for silent answers above `mostseconds`.

## Example: receive a file, move it, send it back

Each language below has the same controller. `postFile` receives the request
body as a file, moves it to the path in the `x-target` header, and answers
`"moved"`. `getFile` sends a file from the `media` folder; a `Range` header
gives 206 with only those bytes. The settings are:

```json
{ "handlers": {
  "bodyfile": { "folder": "/srv/uploads", "public": true },
  "files": { "media": { "folder": "/srv/media" } }
} }
```

Put the uploads folder and the target on the same disk, so the move is a
rename. In a real application, never take the target path from the client:
build it from a checked name inside your own folder. The test
`crates/kyckr/tests/it/file_languages.rs` runs this controller in every
language with bytes that are not UTF-8.

Java:

```java
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;

@RequestRoute("/files")
@Public
class FilesController {
    @PostRoute("/{name}")
    String postFile(@FromPath String name, @FromBodyFile String file, @FromHeader("x-target") String target) throws java.io.IOException {
        Files.move(Path.of(file), Path.of(target), StandardCopyOption.REPLACE_EXISTING);
        return "moved";
    }

    @GetRoute("/{name}")
    @FileAnswer("media")
    String getFile(@FromPath String name) {
        return name;
    }
}
```

Groovy:

```groovy
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.StandardCopyOption

@RequestRoute('/files')
@Public
class FilesController {
    @PostRoute("/{name}")
    String postFile(@FromPath String name, @FromBodyFile String file, @FromHeader('x-target') String target) {
        Files.move(Path.of(file), Path.of(target), StandardCopyOption.REPLACE_EXISTING)
        return 'moved'
    }

    @GetRoute("/{name}")
    @FileAnswer('media')
    String getFile(@FromPath String name) {
        return name
    }
}
```

C++:

```cpp
#pragma once
#include <filesystem>
#include <string>

class [[RequestRoute("/files")]] [[Public]] FilesController {
public:
    [[PostRoute("/{name}")]]
    std::string postFile([[FromPath]] std::string name, [[FromBodyFile]] std::string file, [[FromHeader("x-target")]] std::string target) {
        std::filesystem::rename(file, target);
        return "moved";
    }

    [[GetRoute("/{name}")]]
    [[FileAnswer("media")]]
    std::string getFile([[FromPath]] std::string name) {
        return name;
    }
};
```

C#:

```csharp
using System.IO;

[RequestRoute("/files")]
[Public]
class FilesController {
    [PostRoute("/{name}")]
    public string PostFile([FromPath] string name, [FromBodyFile] string file, [FromHeader("x-target")] string target) {
        File.Move(file, target, true);
        return "moved";
    }

    [GetRoute("/{name}")]
    [FileAnswer("media")]
    public string GetFile([FromPath] string name) {
        return name;
    }
}
```

F#:

```fsharp
open System.IO

[<RequestRoute("/files")>]
[<Public>]
type FilesController() =
    [<PostRoute("/{name}")>]
    member this.PostFile([<FromPath>] name: string, [<FromBodyFile>] file: string, [<FromHeader("x-target")>] target: string) : string =
        File.Move(file, target, true)
        "moved"

    [<GetRoute("/{name}")>]
    [<FileAnswer("media")>]
    member this.GetFile([<FromPath>] name: string) : string =
        name
```

JavaScript:

```js
@RequestRoute("/files")
@Public
export class FilesController {
  static #FILE_SYSTEM = process.getBuiltinModule('node:fs')

  /**
   * @param {string} name
   * @param {string} file
   * @param {string} target
   * @returns {string}
   */
  @PostRoute("/{name}")
  postFile(@FromPath name, @FromBodyFile file, @FromHeader("x-target") target) {
    FilesController.#FILE_SYSTEM.renameSync(file, target)
    return 'moved'
  }

  /**
   * @param {string} name
   * @returns {string}
   */
  @GetRoute("/{name}")
  @FileAnswer("media")
  getFile(@FromPath name) {
    return name
  }
}
```

TypeScript:

```ts
import { renameSync } from 'node:fs'

@RequestRoute("/files")
@Public
export class FilesController {
  @PostRoute("/{name}")
  postFile(@FromPath name: string, @FromBodyFile file: string, @FromHeader("x-target") target: string): string {
    renameSync(file, target)
    return 'moved'
  }

  @GetRoute("/{name}")
  @FileAnswer("media")
  getFile(@FromPath name: string): string {
    return name
  }
}
```

Kotlin:

```kotlin
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.StandardCopyOption

@RequestRoute("/files")
@Public
class FilesController {
    @PostRoute("/{name}")
    fun postFile(@FromPath name: String, @FromBodyFile file: String, @FromHeader("x-target") target: String): String {
        Files.move(Path.of(file), Path.of(target), StandardCopyOption.REPLACE_EXISTING)
        return "moved"
    }

    @GetRoute("/{name}")
    @FileAnswer("media")
    fun getFile(@FromPath name: String): String {
        return name
    }
}
```

Dart:

```dart
import 'dart:io';

@RequestRoute("/files")
@Public
class FilesController {
  @PostRoute("/{name}")
  String postFile(@FromPath String name, @FromBodyFile String file, @FromHeader("x-target") String target) {
    File(file).renameSync(target);
    return 'moved';
  }

  @GetRoute("/{name}")
  @FileAnswer("media")
  String getFile(@FromPath String name) {
    return name;
  }
}
```

PHP:

```php
<?php
#[RequestRoute("/files")]
#[Public]
class FilesController {
    #[PostRoute("/{name}")]
    public function postFile(#[FromPath] string $name, #[FromBodyFile] string $file, #[FromHeader("x-target")] string $target): string {
        rename($file, $target);
        return 'moved';
    }

    #[GetRoute("/{name}")]
    #[FileAnswer("media")]
    public function getFile(#[FromPath] string $name): string {
        return $name;
    }
}
```

Ruby:

```ruby
#[RequestRoute("/files")]
#[Public]
class FilesController
  # @param name [String]
  # @param file [String]
  # @param target [String]
  # @return [String]
  #[PostRoute("/{name}")]
  def post_file(
    #[FromPath]
    name,
    #[FromBodyFile]
    file,
    #[FromHeader("x-target")]
    target
  )
    File.rename(file, target)
    "moved"
  end

  # @param name [String]
  # @return [String]
  #[GetRoute("/{name}")]
  #[FileAnswer("media")]
  def get_file(
    #[FromPath]
    name
  )
    name
  end
end
```

Python:

```python
import os
from typing import Annotated


@request_route("/files")
@public
class FilesController:
    @post_route("/{name}")
    def post_file(self, name: Annotated[str, from_path], file: Annotated[str, from_body_file], target: Annotated[str, from_header("x-target")]) -> str:
        os.replace(file, target)
        return "moved"

    @get_route("/{name}")
    @file_answer("media")
    def get_file(self, name: Annotated[str, from_path]) -> str:
        return name
```

Go:

```go
import (
	"os"
)

// @RequestRoute("/files")
// @Public
type FilesController struct {
}

// @PostRoute("/{name}")
func (controller *FilesController) PostFile(
// @FromPath
 name string,
// @FromBodyFile
 file string,
// @FromHeader("x-target")
 target string) string {
	return controller.answer(os.Rename(file, target))
}

func (controller *FilesController) answer(failure error) string {
	if failure != nil {
		return "not moved"
	}
	return "moved"
}

// @GetRoute("/{name}")
// @FileAnswer("media")
func (controller *FilesController) GetFile(
// @FromPath
 name string) string {
	return name
}
```

Rust:

```rust
#[RequestRoute("/files")]
#[Public]
struct FilesController {}
impl FilesController {
    fn new() -> Self { Self {} }

    #[PostRoute("/{name}")]
    fn post_file(&self, #[FromPath] name: String, #[FromBodyFile] file: String, #[FromHeader("x-target")] target: String) -> String {
        Self::answer(std::fs::rename(&file, &target))
    }

    fn answer(result: std::io::Result<()>) -> String {
        match result {
            Ok(()) => String::from("moved"),
            Err(_) => String::from("not moved"),
        }
    }

    #[GetRoute("/{name}")]
    #[FileAnswer("media")]
    fn get_file(&self, #[FromPath] name: String) -> String {
        name
    }
}
```

Lua:

```lua
-- @RequestRoute("/files")
-- @Public
---@class FilesController
FilesController = {}

---@param name string
---@param file string
---@param target string
---@return string
-- @PostRoute("/{name}")
function FilesController:post_file(
  -- @FromPath
  name,
  -- @FromBodyFile
  file,
  -- @FromHeader("x-target")
  target
)
  assert(os.rename(file, target))
  return "moved"
end

---@param name string
---@return string
-- @GetRoute("/{name}")
-- @FileAnswer("media")
function FilesController:get_file(
  -- @FromPath
  name
)
  return name
end
```

## Streamed answers

A Go method can send a body that it writes while it is sent, of any size, for
example a zip of a folder built on the fly. Return an `*http.Response` whose
`Body` is an `io.Reader` and whose `ContentLength` is `-1` (size not known) or
the real size when that is above 8 MiB. The headers you set, such as
`content-type` and `content-disposition`, are sent first. Without a
`content-type`, the body is sent as `application/octet-stream`.

```go
// @GetRoute("/{name}")
func (controller *ArchiveController) GetArchive(
	// @FromPath
	name string,
) *http.Response {
	reader, writer := io.Pipe()
	go controller.zipFolder(name, writer)
	header := http.Header{}
	header.Set("content-type", "application/zip")
	header.Set("content-disposition", "attachment; filename=\"folder.zip\"")
	return &http.Response{StatusCode: http.StatusOK, Header: header, Body: reader, ContentLength: -1}
}
```

- The body travels in pieces of 256 KiB. It has no size limit.
- When `ContentLength` is the real size, the client gets a `content-length`
  header and can show the total size and the time left. With `-1` the body is
  sent chunked, without a size. A `content-length` header that you set
  yourself together with `-1` counts as the size.
- The body must have exactly the size you set. When it is shorter or longer,
  the server ends the connection before the client has all the bytes, and
  writes one `handler.body_failed` log line with `KY2241`. This also holds for
  small answers with a `ContentLength` above 0. The last piece waits until
  your reader ends, so end the reader right after the last byte.
- A slow client slows the handler: the server keeps only a few pieces.
- When the reader fails (for example `writer.CloseWithError`), the
  connection ends without the closing chunk. The client sees a failed
  download, never a short success.
- When the client goes away, the handler process is ended.
- The route deadline counts until the headers are sent. After that, the
  handler must send a piece at least once every 60 seconds.
- For byte ranges, read the `range` header yourself, seek, and answer `206`
  with `content-range` and the range's size in `ContentLength`.
- This works in the default `warm` isolation mode. In `process` mode, and in
  the other languages, the 16 MiB answer limit below still applies.
  [ADR 0159](adr/0159-handler-answer-bodies-stream-in-pieces.md) has the
  design.

## Limits

| What | Limit |
| --- | --- |
| Request body | 1 MiB. Set `server.maxbody` for more, up to 12 MiB. A larger body gets 413. |
| Request text | UTF-8 only. Other bytes get 400. |
| Answer | 16 MiB for the whole handler message. A larger answer gets 500. A Go streamed answer has no limit (see Streamed answers). |
| Binary answer | Go and C++ only. |
| `HEAD` | Runs the `@HeadRoute` method when the class has one. Otherwise it runs the `GET` method, and the handler sees `GET`. No body is sent. |
