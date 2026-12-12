@RequestRoute("/orders/{id}")
@Public
class OrdersIdController {
  @GetRoute
  Object? get() {
    return {'id': 1};
  }
}
