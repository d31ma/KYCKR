package main

// @RequestRoute("/orders")
// @Public
type OrdersController struct{}

// @GetRoute("/{id}")
// @ResponseStatus(201)
func (controller *OrdersController) GetOrder(
	// @FromPath
	id int,
	// @FromQuery
	limit int) int {
	return id + limit
}
