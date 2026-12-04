use super::{
    CppYonAccess, CppYonIdentity, CppYonMiddleware, CppYonPath, CppYonRoute, CppYonSocket,
    CppYonWorker,
};
use crate::Failure;
use crate::KyckrCode;
use crate::tac_cpp::{CppAttribute, CppClass, CppFailure, CppFile, CppMarkerCheck, CppSetup};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use yckr_core::plan::Route;

pub(crate) struct CppYonController {
    pub(crate) file: CppFile,
    pub(crate) source: String,
    pub(crate) path: PathBuf,
    pub(crate) routes: Vec<Route>,
}

impl CppYonController {
    pub(crate) const CODE: u16 = 2015;
    const ROUTE_MARKER: &'static str = "RequestRoute";
    const MAX_ROUTES: usize = 64;
    const NOT_A_CONTROLLER: &'static str = "A C++ file in server/controllers is a controller: write `class [[RequestRoute(\"/orders\")]] OrderController`. A [[Service]] goes in server/services and a [[Delegate]] in server/delegates, and a controller reaches them with [[Needs]] fields. An [[ErrorHandler]] and the one [[IdentityProvider]] also live in server/controllers, and a [[SocketRoute(\"/chat\")]] class keeps a WebSocket open. A test unit goes in server/tests, and root middleware is a `class Middleware` in middleware.hpp at the project root";
    const ROUTE_COUNT: &'static str = "A [[RequestRoute]] controller declares from 1 to 64 route methods. Mark a method with [[GetRoute]], [[PostRoute]], [[PutRoute]], [[PatchRoute]] or [[DeleteRoute]]: [[GetRoute]] means the method answers GET requests";
    const TWICE: &'static str = "Two methods answer the same HTTP method and path. Each route path and HTTP method pair needs one method";

    pub(crate) fn read(path: &Path, source: &str) -> Result<Self, Failure> {
        let controller = Self::routed(CppYonWorker::is_worker(path), path, source)?;
        CppSetup::refuse_elsewhere(path, &controller.file.class)?;
        Ok(controller)
    }

    fn routed(worker: bool, path: &Path, source: &str) -> Result<Self, Failure> {
        if worker {
            return CppYonWorker::read(path, source);
        }
        let read = [Self::controller, CppYonMiddleware::read]
            [usize::from(CppYonMiddleware::is_middleware(path))];
        read(path, source)
    }

    fn controller(path: &Path, source: &str) -> Result<Self, Failure> {
        let file = CppFile::read(path, source)?;
        CppMarkerCheck::check(path, &file.class)?;
        let socket = CppYonSocket::marker(&file.class);
        let routes = socket.map_or_else(
            || Self::request_routes(path, &file.class),
            |marker| CppYonSocket::read(path, &file.class, marker).map(|route| vec![route]),
        )?;
        Ok(Self {
            file,
            source: source.to_owned(),
            path: path.to_path_buf(),
            routes,
        })
    }

    pub(crate) fn handles_errors(&self) -> bool {
        self.file
            .class
            .markers
            .iter()
            .any(|marker| marker.name == Self::ROUTE_MARKER)
    }

    fn routes_of(path: &Path, class: &CppClass) -> Result<Vec<Route>, Failure> {
        if let Some(marker) = CppYonIdentity::marker(class) {
            return CppYonIdentity::routes(path, class, marker);
        }
        let marker = Self::route_marker(path, class)?;
        let base = CppYonPath::of(path, marker)?;
        let access = CppYonAccess::read(&class.markers);
        CppYonRoute::all(path, class, &base, &access)
    }

    fn request_routes(path: &Path, class: &CppClass) -> Result<Vec<Route>, Failure> {
        let routes = Self::routes_of(path, class)?;
        Self::check_routes(path, &routes)?;
        Ok(routes)
    }

    fn route_marker<'a>(path: &Path, class: &'a CppClass) -> Result<&'a CppAttribute, Failure> {
        class
            .markers
            .iter()
            .find(|marker| marker.name == Self::ROUTE_MARKER)
            .ok_or_else(|| {
                CppFailure::coded(
                    KyckrCode::of(Self::CODE),
                    path,
                    class.name_at,
                    Self::NOT_A_CONTROLLER,
                )
            })
    }

    fn check_routes(path: &Path, routes: &[Route]) -> Result<(), Failure> {
        let counted = (1..=Self::MAX_ROUTES).contains(&routes.len());
        let pairs: BTreeSet<(&str, Option<&str>)> = routes
            .iter()
            .map(|route| (route.verb.as_str(), route.pattern.as_deref()))
            .collect();
        let unique = pairs.len() == routes.len();
        let problem = [(counted, Self::ROUTE_COUNT), (unique, Self::TWICE)]
            .into_iter()
            .find(|(passed, _)| !passed);
        problem.map_or(Ok(()), |(_, message)| {
            Err(CppFailure::coded(
                KyckrCode::of(Self::CODE),
                path,
                0,
                message,
            ))
        })
    }
}
