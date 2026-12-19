#pragma once

class [[HTTPClient("/billing")]] BillingClient {
public:
    [[GetRequest("/surcharge")]]
    yckr::json::JsonNode surcharge() const;
};
