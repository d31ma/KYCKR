
object Middleware {
    fun before(exchange: com.sun.net.httpserver.HttpExchange) {
        exchange.responseHeaders.add("x-phase", "seen-" + exchange.requestMethod)
        exchange.sendResponseHeaders(204, -1)
    }

    fun after(exchange: com.sun.net.httpserver.HttpExchange) {
        exchange.responseHeaders.add("x-phase", "seen-" + exchange.requestMethod)
        exchange.sendResponseHeaders(204, -1)
    }
}
