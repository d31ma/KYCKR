@RequestRoute("/orders/{id}")
@Public
class OrdersIdController {
    @GetRoute
    fun get(): Any? {
        return mapOf("id" to 1)
    }
}
