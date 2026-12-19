#pragma once

class [[HTTPClient]] LedgerClient {
public:
    [[Gateway({"class":"server/services/LedgerService.py"})]]
    yckr::json::JsonNode balance(const yckr::json::JsonNode& account) const;

    [[Gateway({"command":["python3","server/helpers/forecast.py"]})]]
    yckr::json::JsonNode forecast(const yckr::json::JsonNode& months) const;
};
