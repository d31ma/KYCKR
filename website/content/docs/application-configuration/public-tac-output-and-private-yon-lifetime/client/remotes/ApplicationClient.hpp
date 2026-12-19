#pragma once

class [[HTTPClient]] ApplicationClient {
public:
    [[GetRequest("/manifest.webmanifest")]]
    Task<yckr::json::JsonNode> load();
};
