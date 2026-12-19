@RequestRoute("/api/greeting")
@Public
export default class GreetingController {
  static _message = 'Hello from the server'

  /** @returns {{message: string}} */
  @GetRoute
  getGreeting() {
    return { message: GreetingController._message }
  }
}
