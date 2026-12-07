
export class Middleware {
  static before(request) {
    return new Response(null, { status: 204, headers: { 'x-phase': `seen-${request.method}` } })
  }

  static after(request) {
    return new Response(null, { status: 204, headers: { 'x-phase': `seen-${request.method}` } })
  }
}
