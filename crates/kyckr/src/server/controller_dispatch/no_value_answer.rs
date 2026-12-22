use axum::body::Body;
use axum::http::header::CONTENT_TYPE;
use axum::http::{Response, StatusCode};
use yckr_contracts::HandlerResponse;
use yckr_core::plan::Route;

pub(in crate::server) struct NoValueAnswer;

impl NoValueAnswer {
    const OK: u16 = 200;
    const NO_CONTENT: u16 = 204;
    const NULL_BODY: &'static str = "null";
    const NO_BODY: &'static str = "";
    const EMPTY_OBJECT: &'static str = "{}";
    const RETURN_TAG: &'static str = "@return";
    const OPEN_MARKS: [char; 2] = ['{', '['];
    const CLOSE_MARKS: [char; 3] = ['}', ']', ' '];
    const UNWRITTEN_MEANS_NO_VALUE: [[&'static str; 2]; 3] = [["", "go"], ["", "rs"], ["", "kt"]];
    const NO_VALUE_TYPES: [&'static str; 11] = [
        "void",
        "Void",
        "Unit",
        "unit",
        "None",
        "()",
        "error",
        "nil",
        "Promise<void>",
        "Task",
        "ValueTask",
    ];

    pub(in crate::server) fn handler_answer(
        route: &Route,
        handler_path: &str,
        response: HandlerResponse,
    ) -> HandlerResponse {
        let declared = Self::declared_type(route);
        let language = Self::extension(handler_path);
        let controller_method = !route.method.is_empty();
        let declares_no_value = Self::declares_no_value(&declared, language, controller_method);
        Self::without_value(declares_no_value, response)
    }

    pub(in crate::server) fn sent_answer(mut response: Response<Body>) -> Response<Body> {
        let no_content = response.status() == StatusCode::NO_CONTENT;
        Self::remove_content_type(no_content, response.headers_mut());
        response
    }

    fn remove_content_type(no_content: bool, headers: &mut axum::http::HeaderMap) {
        if no_content {
            headers.remove(CONTENT_TYPE);
        }
    }

    fn without_value(declares_no_value: bool, mut response: HandlerResponse) -> HandlerResponse {
        if !declares_no_value || !Self::is_empty_success(&response) {
            return response;
        }
        response.status = Self::NO_CONTENT;
        response.body = None;
        response
    }

    fn is_empty_success(response: &HandlerResponse) -> bool {
        let text = response
            .body
            .as_ref()
            .map_or(Self::NO_BODY, |body| body.data.as_str());
        [
            (Self::OK, Self::NULL_BODY),
            (Self::OK, Self::EMPTY_OBJECT),
            (Self::NO_CONTENT, Self::NO_BODY),
        ]
        .contains(&(response.status, text))
    }

    fn declares_no_value(declared: &str, language: &str, controller_method: bool) -> bool {
        let written = Self::NO_VALUE_TYPES.contains(&declared);
        let unwritten = Self::UNWRITTEN_MEANS_NO_VALUE.contains(&[declared, language]);
        [written, [controller_method, unwritten] == [true, true]].contains(&true)
    }

    fn extension(handler_path: &str) -> &str {
        handler_path
            .rsplit_once('.')
            .map_or("", |(_, extension)| extension)
    }

    fn declared_type(route: &Route) -> String {
        let written = route.returns.trim();
        if written.is_empty() {
            return Self::documented_type(&route.documentation);
        }
        written.to_owned()
    }

    fn documented_type(documentation: &str) -> String {
        documentation
            .lines()
            .find_map(Self::tagged_type)
            .unwrap_or_default()
    }

    fn tagged_type(line: &str) -> Option<String> {
        let (_, rest) = line.split_once(Self::RETURN_TAG)?;
        let rest = rest.strip_prefix('s').unwrap_or(rest).trim_start();
        let inner = rest.trim_start_matches(Self::OPEN_MARKS);
        inner.split(Self::CLOSE_MARKS).next().map(str::to_owned)
    }
}
