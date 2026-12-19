#pragma once

class [[HTTPClient]] ReportClient {
public:
    [[Gateway({"class":"server/services/ReportService.py"})]]
    yckr::json::JsonNode summarize(const yckr::json::JsonNode& period) const;

    [[Gateway({"command":["python3","server/helpers/forecast.py"]})]]
    yckr::json::JsonNode forecast(const yckr::json::JsonNode& months) const;
};
