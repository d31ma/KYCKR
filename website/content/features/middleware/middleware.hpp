#pragma once
#include <optional>

class Middleware {
public:
    std::optional<yckr::http::HttpResponseMessage> before(const yckr::http::HttpRequestMessage& request) {
        bool isPrivate = request.requestUri.rfind("/private", 0) == 0;
        if (!isPrivate || request.headers.get("Authorization") == "let-me-in") {
            return std::nullopt;
        }
        yckr::http::HttpResponseMessage response;
        response.statusCode = yckr::http::HttpStatusCode::Unauthorized;
        response.headers.add("content-type", "application/json");
        response.content = yckr::http::StringContent("{\"error\":\"Unauthorized\"}");
        return response;
    }

    yckr::http::HttpResponseMessage after(const yckr::http::HttpRequestMessage& request) {
        yckr::http::HttpResponseMessage response;
        response.statusCode = yckr::http::HttpStatusCode::NoContent;
        response.headers.add("x-served-by", "tachyon");
        return response;
    }
};
