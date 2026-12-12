@RequestRoute("/orders/{id}")
@Public
export class OrdersIdController {
  @GetRoute
  get() {
    return OrdersIdController.found()
  }

  @DeleteRoute
  delete() {
    return {}
  }

  static found() {
    return { found: true }
  }
}
