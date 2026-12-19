#pragma once
#include "../models/Greeting.hpp"

class [[TestSetup]] HelloTestSetup {
public:
    static BehaviorAdapters configure() {
        BehaviorAdapters adapters;
        adapters.http["greeting"] = [](const yckr::http::HttpRequestMessage&) {
            return yckr::json::JsonSerializer::serializeToNode(Greeting{"Hi"});
        };
        return adapters;
    }
};
