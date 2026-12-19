#pragma once

class [[Setup]] CatalogSetup {
public:
    static BehaviorAdapters configure(const BehaviorExecution&) {
        BehaviorAdapters adapters;
        adapters.http["catalog"] = [](const yckr::http::HttpRequestMessage&) {
            yckr::json::JsonArray products;
            products.add("anvil");
            products.add("rope");
            return yckr::json::JsonNode(products);
        };
        return adapters;
    }
};
