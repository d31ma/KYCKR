use super::backend_life::BackendLife;
use crate::backend_secret::BackendSecret;
use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderValue, Request, Response, StatusCode};
use axum::routing::get;
use std::sync::Arc;
use yckr_contracts::{PRODUCT_VERSION, ProductName};
use yckr_serve::backend_status::BackendStatus;
use yckr_serve::status_route::StatusRoute;

#[derive(Clone)]
pub(crate) struct StatusAnswer {
    secret: Arc<BackendSecret>,
    life: Arc<BackendLife>,
}

impl StatusAnswer {
    const JSON: &'static str = "application/json";

    pub(crate) fn router(secret: Arc<BackendSecret>, life: Arc<BackendLife>) -> Router {
        Router::new()
            .route(StatusRoute::PATH, get(Self::answer))
            .with_state(Self { secret, life })
    }

    fn answer(
        State(answer): State<Self>,
        request: Request<Body>,
    ) -> std::future::Ready<Response<Body>> {
        let (mut parts, _body) = request.into_parts();
        let supplied = parts.headers.remove(BackendSecret::HEADER);
        let admitted = answer.secret.matches(supplied.as_ref());
        std::future::ready(answer.reply(admitted))
    }

    fn reply(&self, admitted: bool) -> Response<Body> {
        if !admitted {
            return Self::unauthorized();
        }
        self.life.frontend_called();
        self.status()
    }

    fn status(&self) -> Response<Body> {
        let view = self.life.view();
        let status = BackendStatus {
            product: ProductName::Kyckr,
            version: PRODUCT_VERSION.to_owned(),
            commit: None,
            state: view.state,
            since_ms: u64::try_from(view.since.elapsed().as_millis()).unwrap_or(u64::MAX),
        };
        let body = serde_json::to_vec(&status).unwrap_or_default();
        let mut response = Response::new(Body::from(body));
        response
            .headers_mut()
            .insert(CONTENT_TYPE, HeaderValue::from_static(Self::JSON));
        response
    }

    fn unauthorized() -> Response<Body> {
        let mut response = Response::new(Body::empty());
        *response.status_mut() = StatusCode::UNAUTHORIZED;
        response
    }
}
