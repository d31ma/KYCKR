
sealed class Middleware {
    public static HttpResponseMessage before(HttpRequestMessage request)
    {
        var response = new HttpResponseMessage(System.Net.HttpStatusCode.NoContent);
        response.Headers.Add("x-phase", "seen-" + request.Method.Method);
        return response;
    }

    public static HttpResponseMessage after(HttpRequestMessage request)
    {
        var response = new HttpResponseMessage(System.Net.HttpStatusCode.NoContent);
        response.Headers.Add("x-phase", "seen-" + request.Method.Method);
        return response;
    }
}
