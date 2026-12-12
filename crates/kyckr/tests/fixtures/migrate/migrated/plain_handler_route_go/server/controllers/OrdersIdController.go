// @RequestRoute("/orders/{id}")
// @Public
type OrdersIdController struct{}

// @GetRoute
func (OrdersIdController) Get() any {
	return map[string]any{"id": 1}
}
