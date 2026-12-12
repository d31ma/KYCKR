<?php
#[RequestRoute("/orders/{id}")]
#[Public]
class OrdersIdController {
    #[GetRoute]
    public function get() {
        return ['id' => 1];
    }
}
