
export class Middleware {
  static before(request: Request): Response {
    return new Response(null, { status: 204, headers: { 'x-phase': `seen-${request.method}` } })
  }

  static after(request: Request): Response {
    return new Response(null, { status: 204, headers: { 'x-phase': `seen-${request.method}` } })
  }
}
