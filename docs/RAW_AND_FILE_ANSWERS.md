# Raw and file answers

Most server methods return a model, and KYCKR writes it as JSON. A method can
also send any other text, with its own status and its own headers. Use this for
XML, HTML, CSV or plain text.

File answers are not available yet. This page describes text answers. Until
file answers exist, the whole answer goes through the handler as one message,
so the size limits below apply.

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

## Limits

| What | Limit |
| --- | --- |
| Request body | 1 MiB. Set `server.maxbody` for more, up to 12 MiB. A larger body gets 413. |
| Request text | UTF-8 only. Other bytes get 400. |
| Answer | 16 MiB for the whole handler message. A larger answer gets 500. |
| Binary answer | Go and C++ only. |
| `HEAD` | Runs the `@HeadRoute` method when the class has one. Otherwise it runs the `GET` method, and the handler sees `GET`. No body is sent. |
