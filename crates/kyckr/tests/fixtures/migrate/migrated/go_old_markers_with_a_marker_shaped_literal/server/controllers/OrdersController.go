package main
// @RequestRoute("/orders")
// @Public
type OrdersController struct{}
// @GetRoute
func (controller *OrdersController) GetOrder() string { return `#[Service]` }
