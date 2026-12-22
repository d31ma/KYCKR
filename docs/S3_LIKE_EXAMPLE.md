# A small S3-like server

This page shows a small S3-like server in one controller. The `aws` command
talks to it: it stores a 1 GiB object, reads its size with `HEAD`, reads a
byte range, gets an XML error, and uses keys with slashes. It uses the markers
in [RAW_AND_FILE_ANSWERS.md](RAW_AND_FILE_ANSWERS.md).

This example has no sign-in. A real server checks the S3 signature in its
identity class (see "The request method for the identity class" in
[RAW_AND_FILE_ANSWERS.md](RAW_AND_FILE_ANSWERS.md)) and uses `@Allow`
instead of `@Public`.

## Settings

`server/application.json`. Put both folders on the same disk, so the move
of an upload is a rename:

```json
{ "handlers": {
  "bodyfile": { "folder": "/srv/s3-like/uploads", "public": true, "maxbytes": 5368709120 },
  "files": { "objects": { "folder": "/srv/s3-like/store" } }
} }
```

## The controller

`server/controllers/ObjectsController.js`:

```javascript
import { existsSync, mkdirSync, renameSync, statSync } from 'node:fs'
import { dirname, join } from 'node:path'

@RequestRoute('/{bucket}')
@Public
export class ObjectsController {
  static #STORE = '/srv/s3-like/store'
  static #OK = 200
  static #NOT_FOUND = 404
  static #XML_START = '<?xml version="1.0" encoding="UTF-8"?>\n'

  /**
   * @param {string} bucket
   * @returns {Response}
   */
  @GetRoute
  getObjects(@FromPath bucket) {
    return this.#listing(bucket)
  }

  /**
   * @param {string} bucket
   * @param {string} key
   * @param {string} file
   * @returns {Response}
   */
  @PutRoute('/{key...}')
  putObject(@FromPath bucket, @FromPath key, @FromBodyFile file) {
    const target = join(ObjectsController.#STORE, bucket, key)
    mkdirSync(dirname(target), { recursive: true })
    renameSync(file, target)
    const tag = `"${statSync(target).size}"`
    return new Response('', { status: ObjectsController.#OK, headers: { etag: tag } })
  }

  /**
   * @param {string} bucket
   * @param {string} key
   * @returns {string}
   */
  @GetRoute('/{key...}')
  @FileAnswer('objects')
  getObject(@FromPath bucket, @FromPath key) {
    return `${bucket}/${key}`
  }

  #listing(bucket) {
    const name = bucket.replace(/[&<>]/g, '')
    if (existsSync(join(ObjectsController.#STORE, bucket))) {
      return this.#xml(ObjectsController.#OK, `<ListBucketResult><Name>${name}</Name><KeyCount>0</KeyCount><IsTruncated>false</IsTruncated></ListBucketResult>`)
    }
    return this.#xml(ObjectsController.#NOT_FOUND, `<Error><Code>NoSuchBucket</Code><Message>The specified bucket does not exist.</Message><BucketName>${name}</BucketName></Error>`)
  }

  #xml(status, body) {
    const text = ObjectsController.#XML_START + body
    return new Response(text, { status, headers: { 'content-type': 'application/xml' } })
  }
}
```

- `PUT /{bucket}/{key...}` gets the body as a file, past `server.maxbody`,
  and moves it into the store. The key keeps its slashes.
- `GET /{bucket}/{key...}` is a file answer: it sends the file in pieces,
  with one byte range (206), `ETag` and a real `HEAD`.
- `GET /{bucket}` answers XML: an empty list, or the S3 error
  `NoSuchBucket` with status 404.
- A missing key gets a plain 404 without a body, because a file answer does
  not tell the client why. The `aws` command shows it as `(404) Not Found`.

## The aws command

Use `path` addressing, so the bucket is the first part of the path:

```ini
[default]
region = us-east-1
s3 =
  addressing_style = path
```

```sh
export AWS_REQUEST_CHECKSUM_CALCULATION=when_required
A="aws --endpoint-url http://127.0.0.1:8080 s3api"
$A put-object --bucket demo --key photos/2026/summer/big.bin --body big.bin
$A head-object --bucket demo --key photos/2026/summer/big.bin
$A get-object --bucket demo --key photos/2026/summer/big.bin --range bytes=1000-1999 range.out
$A list-objects-v2 --bucket nobucket
```

`AWS_REQUEST_CHECKSUM_CALCULATION=when_required` asks the `aws` command to
send the plain body. This example does not read the `aws-chunked` form.
To read it, the controller decodes the stored body file itself: the
`aws-chunked` form wraps the object in chunks, each with a SigV4 chunk
signature that only the application's keys can check. Decoding from the
`@FromBodyFile` file costs one extra copy on disk, about the size of the
object, and one more read. KYCKR does not decode it (ADR 0156).

## Beside a web page

The routes above own every first path segment, so they clash with a web
page on the same server. Put the controller under a prefix that the page
never uses, `@RequestRoute('/s3/{bucket}')`, and give the `aws` command the
prefix in its endpoint:

```sh
aws --endpoint-url http://127.0.0.1:8080/s3 s3api head-object --bucket demo --key photos/2026/summer/big.bin
```

The `aws` command keeps the endpoint path, so it sends
`HEAD /s3/demo/photos/2026/summer/big.bin` (tested with aws-cli 2.39.4).
The `Host` header is always the endpoint host, such as `127.0.0.1:8080`,
so a route by host name such as `s3.<host>` needs DNS or a hosts file for
local use. Some clients refuse an endpoint with a path; minio-go is said
to (not tested). Such a client needs a second listener: see
[On its own port](#on-its-own-port).

The last command prints:

```text
An error occurred (NoSuchBucket) when calling the ListObjectsV2 operation: The specified bucket does not exist.
```

## On its own port

Some clients refuse an endpoint with a path. Give the S3 controller its own
listener instead. Add this to `server/application.json`:

```json
{
  "listeners": {
    "objects": {
      "port": 9000,
      "controllers": ["ObjectController"],
      "hosts": ["objects.example.test"]
    }
  }
}
```

The client then uses `--endpoint-url http://127.0.0.1:9000`, with no path.
The controller's routes answer only on port 9000. The page and its other
routes answer only on the main port. The listener binds loopback unless
`host` names another address. See `listeners` in
[Application configuration](APPLICATION_CONFIGURATION.md) and ADR 0159.
