// @HTTPClient("/api")
type OrderClient interface {
	// @PostRequest("/orders")
	Send(
		// @RequestBody
		order BehaviorValue,
	) (OrderInput, error)
}
