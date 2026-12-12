@RequestRoute("/")
@Public
export class HomeController {
  @GetRoute
  async get() {
    return { ok: true, framework: 'Tachyon' }
  }
}
