#pragma once

class [[Setup]] OverrideSetup {
public:
    static BehaviorAdapters configure(const BehaviorExecution&) {
        BehaviorAdapters adapters;
        adapters.http["override"] = [](const yckr::http::HttpRequestMessage&) {
            yckr::json::JsonObject answer;
            answer["message"] = "Custom adapter wins";
            return yckr::json::JsonNode(answer);
        };
        return adapters;
    }
};
