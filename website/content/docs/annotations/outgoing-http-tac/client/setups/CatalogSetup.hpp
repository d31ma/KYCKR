#pragma once

class [[Setup]] CatalogSetup {
public:
    static BehaviorAdapters configure(const BehaviorExecution&) {
        BehaviorAdapters adapters;
        adapters.http["catalog"] = [](const yckr::http::HttpRequestMessage&) {
            yckr::json::JsonArray items;
            items.add("anvil");
            yckr::json::JsonObject answer;
            answer["items"] = items;
            return yckr::json::JsonNode(answer);
        };
        return adapters;
    }
};
