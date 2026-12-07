
class Middleware {
    static void before(com.sun.net.httpserver.HttpExchange exchange) throws java.io.IOException {
        exchange.getResponseHeaders().add("x-phase", "seen-" + exchange.getRequestMethod());
        exchange.sendResponseHeaders(204, -1);
    }

    static void after(com.sun.net.httpserver.HttpExchange exchange) throws java.io.IOException {
        exchange.getResponseHeaders().add("x-phase", "seen-" + exchange.getRequestMethod());
        exchange.sendResponseHeaders(204, -1);
    }
}
