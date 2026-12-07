
@RequestRoute("/products")
@Public
class ProductsController {
@GetRoute()
async get() { return BehaviorChecksDelegate.exerciseBehaviors(new AbortController().signal); }
}