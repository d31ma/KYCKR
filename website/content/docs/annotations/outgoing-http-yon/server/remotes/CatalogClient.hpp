#pragma once

class [[HTTPClient]] CatalogClient {
public:
    [[GetRequest("/products")]]
    yckr::json::JsonNode all([[RequestParam("page")]] int page) const;

    [[PostRequest("/products")]]
    yckr::json::JsonNode add([[RequestBody]] const yckr::json::JsonNode& product);
};
