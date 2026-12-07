
struct Middleware;
impl Middleware {
    #[allow(non_snake_case)]
    fn before(request: &http::Request<Vec<u8>>) -> http::Response<Vec<u8>> {
        let phase = format!("seen-{}", request.method());
        http::Response::builder().status(204).header("x-phase", phase).body(Vec::new()).unwrap_or_default()
    }

    #[allow(non_snake_case)]
    fn after(request: &http::Request<Vec<u8>>) -> http::Response<Vec<u8>> {
        let phase = format!("seen-{}", request.method());
        http::Response::builder().status(204).header("x-phase", phase).body(Vec::new()).unwrap_or_default()
    }
}
