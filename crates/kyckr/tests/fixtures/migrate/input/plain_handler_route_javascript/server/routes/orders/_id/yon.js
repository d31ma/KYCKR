// @ts-check

export class Handler {
  static GET(request) {
    return { id: request.path }
  }

  static POST() {
    return Handler.saved()
  }

  static saved() {
    return { saved: true }
  }
}
