@request_route("/orders/{id}")
@public
class OrdersIdController:
    __label = "order"

    @get_route
    def get(self, request):
        return {"label": OrdersIdController.__label}

    @delete_route
    def delete(self):
        return {}
