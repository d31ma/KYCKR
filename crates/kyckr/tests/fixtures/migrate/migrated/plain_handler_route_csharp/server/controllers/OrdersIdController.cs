[RequestRoute("/orders/{id}")]
[Public]
class OrdersIdController {
    [GetRoute]
    public object Get() {
        return new { id = 1 };
    }
}
