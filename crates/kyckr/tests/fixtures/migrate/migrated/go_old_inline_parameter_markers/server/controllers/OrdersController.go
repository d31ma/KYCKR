package main
// @RequestRoute("/orders")
// @Public
type OrdersController struct{}
// @GetRoute("/{id}")
func (controller *OrdersController) GetOrder(
	// @FromPath
	id int,
	// @FromQuery
	limit int) int { return id + limit }
