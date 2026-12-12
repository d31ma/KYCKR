#include <string>

class Handler {
public:
    static std::string GET() {
        return Handler::label();
    }

    static void DELETE() {}

    static std::string label() { return "order"; }
};
