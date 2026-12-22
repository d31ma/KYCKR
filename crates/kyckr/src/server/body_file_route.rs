use super::ServerResponse;
use crate::{Failure, KyckrCode, YonIsolationPolicy};
use axum::body::{Body, BodyDataStream, Bytes};
use axum::http::header::CONTENT_LENGTH;
use axum::http::{HeaderMap, Response, StatusCode};
use futures_util::StreamExt as _;
use kyckr_files::bodies::{
    BodyFile, BodyFileReceiver, BodyFileSettings, BodyFiles, BodyRefusal, FreeSpace, LongCall,
    LongCalls,
};
use serde_json::Value;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::time::Interval;
use tokio_util::sync::CancellationToken;
use yckr_core::failure::diagnostic;
use yckr_core::plan::{ParameterSource, Route, RouteParameter};
use yckr_core::route_access::RouteAccess;
use yckr_core::routing::RoutePath;
use yckr_source::application::ApplicationConfig;

pub(in crate::server) struct BodyFileRoute;

impl BodyFileRoute {
    const CODE: u16 = 2210;
    const TICK: Duration = Duration::from_secs(1);

    pub(in crate::server) fn start<'a>(
        routes: impl IntoIterator<Item = &'a Route>,
        application: &ApplicationConfig,
    ) -> Result<Option<Arc<BodyFiles>>, Failure> {
        let marked: Vec<&Route> = routes
            .into_iter()
            .filter(|route| Self::marked(route))
            .collect();
        Self::start_when_marked(&marked, application)
    }

    pub(in crate::server) fn long_calls<'a>(
        routes: impl IntoIterator<Item = &'a Route>,
        application: &ApplicationConfig,
    ) -> Result<Arc<LongCalls>, Failure> {
        let known: Vec<String> = routes
            .into_iter()
            .filter(|route| Self::marked(route))
            .map(Self::name)
            .collect();
        let calls = LongCalls::from_document(&Self::document(application))?;
        calls.check_routes(&known)?;
        Ok(Arc::new(calls))
    }

    pub(in crate::server) fn longest(calls: &LongCalls, route: &Route) -> Option<Duration> {
        calls.longest(&route.verb, &Self::path(route))
    }

    pub(in crate::server) fn marked(route: &Route) -> bool {
        route.parameters.iter().any(Self::is_body_file)
    }

    pub(in crate::server) async fn receive(
        files: Option<&Arc<BodyFiles>>,
        headers: &HeaderMap,
        body: Body,
        stopping: &CancellationToken,
    ) -> Result<BodyFile, Response<Body>> {
        let files = files.ok_or_else(|| Self::answer(&BodyRefusal::busy()))?;
        Self::receive_all(files, Self::length(headers), body, stopping)
            .await
            .map_err(|refusal| Self::answer(&refusal))
    }

    fn name(route: &Route) -> String {
        LongCall::route_name(&route.verb, &Self::path(route))
    }

    fn path(route: &Route) -> String {
        RoutePath::template(route.pattern.as_deref().unwrap_or_default())
    }

    fn start_when_marked(
        marked: &[&Route],
        application: &ApplicationConfig,
    ) -> Result<Option<Arc<BodyFiles>>, Failure> {
        if marked.is_empty() {
            return Ok(None);
        }
        Self::start_files(marked, application).map(Some)
    }

    fn start_files(
        marked: &[&Route],
        application: &ApplicationConfig,
    ) -> Result<Arc<BodyFiles>, Failure> {
        let settings = BodyFileSettings::from_document(&Self::document(application))?;
        Self::check_folder(&settings, marked[0])?;
        Self::check_isolation(Self::firecracker(application)?, marked[0])?;
        marked
            .iter()
            .try_for_each(|route| Self::check_public(&settings, route))?;
        BodyFiles::start(&settings, Box::new(FreeSpace)).map_err(|error| {
            Self::failure(
                format!("The body file folder could not be prepared: {error}."),
                "Choose a writable local folder for handlers.bodyfile.folder.",
            )
        })
    }

    fn firecracker(application: &ApplicationConfig) -> Result<bool, Failure> {
        let policy = YonIsolationPolicy::from_application(application)?;
        Ok(matches!(policy, YonIsolationPolicy::Firecracker(_)))
    }

    fn check_folder(settings: &BodyFileSettings, route: &Route) -> Result<(), Failure> {
        if settings.folder.is_some() {
            return Ok(());
        }
        Err(Self::failure(
            format!(
                "The route method '{}' uses @FromBodyFile, but handlers.bodyfile.folder is not set.",
                route.method
            ),
            "Set handlers.bodyfile.folder in server/application.json to a local folder.",
        ))
    }

    fn check_isolation(firecracker: bool, route: &Route) -> Result<(), Failure> {
        if !firecracker {
            return Ok(());
        }
        Err(Self::failure(
            format!(
                "The route method '{}' uses @FromBodyFile, which handlers in firecracker isolation cannot read.",
                route.method
            ),
            "Use warm or process isolation, or remove @FromBodyFile.",
        ))
    }

    fn check_public(settings: &BodyFileSettings, route: &Route) -> Result<(), Failure> {
        if settings.public || route.access != RouteAccess::Public {
            return Ok(());
        }
        Err(Self::failure(
            format!(
                "The route method '{}' is @Public and uses @FromBodyFile.",
                route.method
            ),
            "Set handlers.bodyfile.public to true to let anyone store a body file, or remove @Public.",
        ))
    }

    fn failure(message: String, help: &str) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(Self::CODE),
            message,
            Some(String::from(help)),
            None,
        ))
    }

    fn document(application: &ApplicationConfig) -> Value {
        application
            .handler_json()
            .and_then(|text| serde_json::from_str::<Value>(text).ok())
            .unwrap_or(Value::Null)
    }

    fn is_body_file(parameter: &RouteParameter) -> bool {
        parameter.source == ParameterSource::BodyFile
    }

    fn length(headers: &HeaderMap) -> Option<u64> {
        headers
            .get(CONTENT_LENGTH)
            .and_then(|value| value.to_str().ok())
            .and_then(|text| text.parse::<u64>().ok())
    }

    async fn receive_all(
        files: &Arc<BodyFiles>,
        length: Option<u64>,
        body: Body,
        stopping: &CancellationToken,
    ) -> Result<BodyFile, BodyRefusal> {
        let mut receiver = files.receive(length, Instant::now())?;
        let mut stream = body.into_data_stream();
        let mut ticks = tokio::time::interval(Self::TICK);
        while let Some(chunk) =
            Self::next_chunk(&receiver, &mut stream, &mut ticks, stopping).await?
        {
            Self::write(&mut receiver, &chunk)?;
        }
        receiver.finish()
    }

    fn write(receiver: &mut BodyFileReceiver, chunk: &Bytes) -> Result<(), BodyRefusal> {
        if chunk.is_empty() {
            return Ok(());
        }
        receiver.write(chunk, Instant::now())
    }

    async fn next_chunk(
        receiver: &BodyFileReceiver,
        stream: &mut BodyDataStream,
        ticks: &mut Interval,
        stopping: &CancellationToken,
    ) -> Result<Option<Bytes>, BodyRefusal> {
        tokio::select! {
            item = stream.next() => Self::chunk(item),
            _ = ticks.tick() => Self::tick(receiver),
            () = stopping.cancelled() => Err(BodyRefusal::busy()),
        }
    }

    fn tick(receiver: &BodyFileReceiver) -> Result<Option<Bytes>, BodyRefusal> {
        receiver
            .check_time(Instant::now())
            .map(|()| Some(Bytes::new()))
    }

    fn chunk(item: Option<Result<Bytes, axum::Error>>) -> Result<Option<Bytes>, BodyRefusal> {
        item.transpose().map_err(|_| BodyRefusal::incomplete())
    }

    fn answer(refusal: &BodyRefusal) -> Response<Body> {
        let status =
            StatusCode::from_u16(refusal.status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        ServerResponse::text(status, refusal.reason())
    }
}
