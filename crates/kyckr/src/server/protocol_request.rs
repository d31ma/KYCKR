use super::HeaderNames;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, Uri};
use yckr_contracts::HandlerRequest;

pub(in crate::server) struct ProtocolRequest;

impl ProtocolRequest {
    const REQUEST_METHOD: HeaderName = HeaderName::from_static("yckr-request-method");
    const UNKNOWN_METHOD: HeaderValue = HeaderValue::from_static("");

    pub(in crate::server) fn copy_headers(request: &mut HandlerRequest, headers: &HeaderMap) {
        headers
            .iter()
            .filter_map(|(name, value)| {
                std::str::from_utf8(value.as_bytes())
                    .ok()
                    .map(|value| (name, value))
            })
            .for_each(|(name, value)| {
                request
                    .headers
                    .entry(name.as_str().to_owned())
                    .or_default()
                    .push(value.to_owned());
            });
        request.headers.insert(
            HeaderNames::REQUEST_ID.as_str().to_owned(),
            vec![request.request_id.clone()],
        );
    }

    pub(in crate::server) fn with_method(headers: &HeaderMap, method: &Method) -> HeaderMap {
        let mut headers = headers.clone();
        let value = HeaderValue::from_str(method.as_str()).unwrap_or(Self::UNKNOWN_METHOD);
        headers.insert(Self::REQUEST_METHOD, value);
        headers
    }

    pub(in crate::server) fn target(uri: &Uri) -> Option<String> {
        uri.path_and_query()
            .map(|target| target.as_str().to_owned())
    }
}
