#pragma once
#include <string>

class [[Service]] OrdersService {
    int attempts = 0;

public:
    [[Retry({"maxRetries":3,"delayMs":10,"multiplier":2,"maxDelayMs":200,"jitterMs":5})]]
    yckr::json::JsonNode submit(std::string id) {
        attempts += 1;
        if (attempts < 3) {
            throw yckr::TacCodedError("the payment gateway is unavailable", "adapter");
        }
        return reportOf(id);
    }

    [[MaxAtOnce({"limit":2,"policy":"block"})]]
    yckr::json::JsonNode report(std::string id) {
        return reportOf(id);
    }

private:
    yckr::json::JsonNode reportOf(const std::string& id) const {
        yckr::json::JsonObject report;
        report["id"] = id;
        report["attempts"] = attempts;
        return report;
    }
};
