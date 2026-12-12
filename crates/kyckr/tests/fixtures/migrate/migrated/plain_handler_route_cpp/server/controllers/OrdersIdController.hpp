#pragma once
#include <string>

class [[RequestRoute("/orders/{id}")]] [[Public]] OrdersIdController {
public:
    [[GetRoute]]
    std::string getOrdersId() {
        return OrdersIdController::label();
    }

    [[DeleteRoute]]
    void deleteOrdersId() {}

    static std::string label() { return "order"; }
};
