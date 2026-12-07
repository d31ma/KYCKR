#[RequestRoute("/products")]
#[Public]
class ProductsController
  #[GetRoute]
  def get_products
    signal = BehaviorSignal.new
    values = { "catalog.size" => "25", "catalog.enabled" => "true" }
    HandlerChecks.check_configuration(values)
    HandlerChecks.check_value_limits
    HandlerChecks.check_validation
    HandlerChecks.check_inactive_configuration(signal)
    context = Behaviors.create(AdaptersSetup, partition: "catalog", signal: signal, profiles: ["test"], properties: values)
    result = HandlerChecks.exercise(context, signal)
    context.dispose
    result
  end
end
