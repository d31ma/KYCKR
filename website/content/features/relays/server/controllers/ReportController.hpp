#pragma once

class [[RequestRoute("/report")]] [[Public]] ReportController {
public:
    [[GetRoute]]
    yckr::http::HttpResponseMessage getReport(const yckr::http::HttpRequestMessage& request) {
        return relay({"perl", "server/relays/report.pl"}, request);
    }
};
