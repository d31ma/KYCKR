@request_route("/products")
@public
class ProductsController:
    @get_route
    async def get_products(self):
        signal = BehaviorSignal()
        values = {'catalog.size': '25', 'catalog.enabled': 'true'}
        HandlerChecksDelegate.check_configuration(values)
        HandlerChecksDelegate.check_value_limits()
        HandlerChecksDelegate.check_validation()
        await HandlerChecksDelegate.check_inactive_configuration(signal)
        context = await Behaviors.create(AdaptersConfiguration, {'partition': 'catalog', 'signal': signal, 'profiles': ['test'], 'properties': values})
        result = await HandlerChecksDelegate.exercise(context, signal)
        context.dispose()
        return result
