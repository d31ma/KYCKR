type Handler struct{}

func (Handler) GET(request *YonRequest) any {
	return map[string]any{"id": 1}
}
