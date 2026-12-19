#pragma once

class [[Setup]] CatalogSetup {
public:
    static BehaviorAdapters configure(const BehaviorExecution& execution) {
        BehaviorAdapters adapters;
        adapters.http["catalog"] = [](const yckr::http::HttpRequestMessage& request) {
            return yckr::json::JsonNode::parse(R"({"items":["anvil"]})");
        };
        return adapters;
    }
};
