// @RequestRoute("/products")
// @Public
// @NeedsAll
// @yon::Needs(CounterService)
type ProductsController struct {
	counter *CounterService
}

// @GetRoute
func (controller *ProductsController) GetProducts() (any, error) {
	return controller.checkedProducts(controller.counter.Value())
}

func (controller *ProductsController) checkedProducts(value int) (any, error) {
	if value != controller.expectedCount() {
		return map[string]any{"error": "injection"}, nil
	}
	return CatalogChecksDelegate{}.Exercise()
}

func (ProductsController) expectedCount() int { return 42 }
