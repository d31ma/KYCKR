<?php
#[RequestRoute("/products")]
#[Public]
class ProductsController {
    #[GetRoute]
    public function getProducts() {
        $signal = new BehaviorSignal();
        $values = ['catalog.size' => '25', 'catalog.enabled' => 'true'];
        HandlerChecksDelegate::checkConfiguration($values);
        HandlerChecksDelegate::checkValueLimits();
        HandlerChecksDelegate::checkValidation();
        HandlerChecksDelegate::checkInactiveConfiguration($signal);
        $context = Behaviors::create(AdaptersConfiguration::class, ['partition' => 'catalog', 'signal' => $signal, 'profiles' => ['test'], 'properties' => $values]);
        $result = HandlerChecksDelegate::exercise($context, $signal);
        header('Content-Type: application/json');
        echo json_encode($result, JSON_THROW_ON_ERROR);
        $context->dispose();
    }
}
