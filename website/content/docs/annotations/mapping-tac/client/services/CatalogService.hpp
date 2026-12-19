#pragma once
#include <string>
#include "../converters/ProductConverter.hpp"

class [[Service]] CatalogService {
public:
    std::string title = "Not mapped.";
    [[Needs]] ProductConverter& productConverter;

    void load() {
        yckr::json::JsonNode product = yckr::json::JsonNode::parse(R"({"detail":{"id":7},"name":"Anvil","extra":"dropped"})");
        yckr::json::JsonNode summary = productConverter.toSummary(product);
        title = summary["kind"].getValue<std::string>() + " " + summary["productId"].toJsonString() + ": " + summary["title"].getValue<std::string>();
    }
};
