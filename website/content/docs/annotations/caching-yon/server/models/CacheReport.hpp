#pragma once

struct CacheReport {
    yckr::json::JsonNode first;
    yckr::json::JsonNode repeat;
    yckr::json::JsonNode written;
    yckr::json::JsonNode refreshed;
};
