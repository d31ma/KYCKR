<?php
use Models\ProductInput;
#[Service]
class ValidationService {
    public function accept(#[Check(ProductInput::class)] array $value): array {
        return $value;
    }
}

