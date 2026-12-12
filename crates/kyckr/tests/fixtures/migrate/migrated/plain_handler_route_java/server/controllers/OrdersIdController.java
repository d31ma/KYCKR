@RequestRoute("/orders/{id}")
@Public
public class OrdersIdController {
    @GetRoute
    public Object get() {
        return "ok";
    }
}
