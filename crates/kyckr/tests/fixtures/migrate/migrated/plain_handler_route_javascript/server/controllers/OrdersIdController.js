// @ts-check

@RequestRoute("/orders/{id}")
@Public
export class OrdersIdController {
  @GetRoute
  get(request) {
    return { id: request.path }
  }

  @PostRoute
  post() {
    return OrdersIdController.saved()
  }

  static saved() {
    return { saved: true }
  }
}
