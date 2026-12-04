use super::{
    CppYonController, CppYonErrors, CppYonGateway, CppYonProvider, CppYonRemote, CppYonShared,
    CppYonStores,
};
use crate::Failure;
use crate::KyckrCode;
use crate::behavior::GatewayDeclaration;
use crate::tac_cpp::{
    CppClass, CppFailure, CppFile, CppFolder, CppLifetime, CppProgram, CppService, CppServiceGraph,
};
use std::path::Path;
use yckr_core::plan::Scope;

pub(crate) struct CppYonGraph {
    pub(crate) providers: Vec<CppYonProvider>,
    pub(crate) gateways: Vec<GatewayDeclaration>,
    shared: Vec<CppYonShared>,
}

impl CppYonGraph {
    const FOLDERS: &'static [&'static str] = &[
        "server/services",
        "server/delegates",
        "server/converters",
        "server/stores",
        "server/remotes",
    ];
    const CONTROLLERS: &'static str = "server/controllers";
    const SHARED_ENTITY: &'static str =
        "One C++ [[Store]] keeps each [[Entity]]; another Store already names this one";
    const TRANSIENT_EVENTS: &'static str = "A Yon C++ class with [[OnEvent]], [[OnStart]] or [[OnStop]] runs with objects that live for the whole request, so no class it works with may be [[Lifetime(\"transient\")]]. Use \"request\" or \"singleton\"";

    pub(crate) fn read(
        root: &Path,
        controller: &CppYonController,
        models: &CppProgram,
        errors: &CppYonErrors,
        stores: &CppYonStores,
    ) -> Result<Self, Failure> {
        let mut graph = CppServiceGraph::within(root, Self::FOLDERS, Self::missing)?;
        Self::add_handler_needs(&mut graph, errors)?;
        Self::add_needs(&mut graph, &controller.path, &controller.file.class)?;
        let services = graph.finish();
        CppYonGateway::refuse_outside(&controller.path, &controller.file.class, false)?;
        let gateways = Self::gateways(root, &services)?;
        let mut providers = services
            .iter()
            .map(|service| CppYonProvider::service(service, models, stores, false))
            .collect::<Result<Vec<_>, _>>()?;
        providers.extend(Self::handler_providers(errors, models, stores, false)?);
        providers.push(CppYonProvider::root(controller, models, stores, false)?);
        let graph = Self {
            providers,
            gateways,
            shared: CppYonShared::read_all(root)?,
        };
        graph.check_entities()?;
        CppYonShared::check_providers(&graph.shared, &graph.providers)?;
        graph.check_captures()?;
        graph.check_transient()?;
        Ok(graph)
    }

    pub(crate) fn targeted(
        root: &Path,
        unit: &Path,
        target: &str,
        models: &CppProgram,
        stores: &CppYonStores,
    ) -> Result<Self, Failure> {
        let mut graph = CppServiceGraph::within(root, Self::FOLDERS, Self::missing)?;
        graph.add_need(unit, 0, target)?;
        let services = graph.finish();
        let gateways = Self::gateways(root, &services)?;
        let providers = services
            .iter()
            .map(|service| CppYonProvider::service(service, models, stores, false))
            .collect::<Result<Vec<_>, _>>()?;
        let graph = Self {
            providers,
            gateways,
            shared: CppYonShared::read_all(root)?,
        };
        graph.check_entities()?;
        CppYonShared::check_providers(&graph.shared, &graph.providers)?;
        graph.check_captures()?;
        graph.check_transient()?;
        Ok(graph)
    }

    pub(crate) fn located(&self) -> String {
        let providers: String = self
            .providers
            .iter()
            .map(|provider| provider.lowered.as_str())
            .collect();
        format!("{}{providers}", CppYonShared::located(&self.shared))
    }

    fn add_handler_needs(
        graph: &mut CppServiceGraph<'_>,
        errors: &CppYonErrors,
    ) -> Result<(), Failure> {
        errors
            .handlers
            .iter()
            .try_for_each(|handler| Self::add_needs(graph, &handler.path, &handler.file.class))
    }

    fn handler_providers(
        errors: &CppYonErrors,
        models: &CppProgram,
        stores: &CppYonStores,
        recorded: bool,
    ) -> Result<Vec<CppYonProvider>, Failure> {
        errors
            .handlers
            .iter()
            .map(|handler| CppYonProvider::handler(handler, models, stores, recorded))
            .collect()
    }

    pub(crate) fn tested(
        root: &Path,
        models: &CppProgram,
        errors: &CppYonErrors,
        stores: &CppYonStores,
    ) -> Result<Self, Failure> {
        let controllers = Self::controllers(root)?;
        let mut graph = CppServiceGraph::within(root, Self::FOLDERS, Self::missing)?;
        graph.add_every()?;
        Self::add_handler_needs(&mut graph, errors)?;
        controllers.iter().try_for_each(|controller| {
            Self::add_needs(&mut graph, &controller.path, &controller.file.class)
        })?;
        let services = graph.finish();
        controllers.iter().try_for_each(|controller| {
            CppYonGateway::refuse_outside(&controller.path, &controller.file.class, false)
        })?;
        let gateways = Self::gateways(root, &services)?;
        let mut providers = services
            .iter()
            .map(|service| CppYonProvider::service(service, models, stores, true))
            .collect::<Result<Vec<_>, _>>()?;
        providers.extend(Self::handler_providers(errors, models, stores, true)?);
        let roots = controllers
            .iter()
            .map(|controller| CppYonProvider::root(controller, models, stores, true))
            .collect::<Result<Vec<_>, _>>()?;
        providers.extend(roots);
        let graph = Self {
            providers,
            gateways,
            shared: CppYonShared::read_all(root)?,
        };
        graph.check_entities()?;
        CppYonShared::check_providers(&graph.shared, &graph.providers)?;
        Ok(graph)
    }

    fn gateways(root: &Path, services: &[CppService]) -> Result<Vec<GatewayDeclaration>, Failure> {
        services
            .iter()
            .try_for_each(|service| CppYonRemote::check(root, service))?;
        Ok(services
            .iter()
            .map(CppYonGateway::declarations)
            .collect::<Result<Vec<_>, _>>()?
            .concat())
    }

    pub(crate) fn has_class(&self, name: &str) -> bool {
        self.providers.iter().any(|provider| provider.name == name)
    }

    fn controllers(root: &Path) -> Result<Vec<CppYonController>, Failure> {
        let read = CppFolder::files(root, Self::CONTROLLERS)?
            .iter()
            .filter(|path| !CppYonErrors::generated(path))
            .map(|path| CppFolder::read(root, path))
            .map(|read| read.and_then(|(path, source)| Self::controller(&path, &source)))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(read.into_iter().flatten().collect())
    }

    fn controller(path: &Path, source: &str) -> Result<Option<CppYonController>, Failure> {
        let handler = CppYonErrors::is_handler(&CppFile::read(path, source)?);
        (!handler)
            .then(|| CppYonController::read(path, source))
            .transpose()
    }

    fn add_needs(
        graph: &mut CppServiceGraph<'_>,
        path: &Path,
        class: &CppClass,
    ) -> Result<(), Failure> {
        for injection in CppLifetime::injections(class) {
            let at = class
                .members
                .iter()
                .find(|member| member.name == injection.field)
                .map_or(0, |member| member.name_at);
            graph.add_need(path, at, &injection.provider)?;
        }
        Ok(())
    }

    fn missing(path: &Path, at: usize, needed: &str) -> Failure {
        CppFailure::coded(
            KyckrCode::of(CppYonController::CODE),
            path,
            at,
            &format!(
                "A C++ [[Needs]] field names a C++ [[Service]] in server/services, a C++ [[Delegate]] in server/delegates, a C++ [[Converter]] in server/converters or a C++ [[HTTPClient]] in server/remotes, and there is no {needed}.hpp in any of them. Write the class in its own file there, named after the class"
            ),
        )
    }

    fn check_entities(&self) -> Result<(), Failure> {
        let kept: Vec<(&CppYonProvider, &str)> = self
            .providers
            .iter()
            .filter_map(|provider| provider.entity.as_deref().map(|entity| (provider, entity)))
            .collect();
        let repeated = kept
            .iter()
            .enumerate()
            .find(|(index, (_, entity))| kept[..*index].iter().any(|(_, seen)| seen == entity));
        repeated.map_or(Ok(()), |(_, (provider, _))| {
            Err(CppFailure::unreadable(
                &provider.path,
                provider.at,
                Self::SHARED_ENTITY,
            ))
        })
    }

    fn check_captures(&self) -> Result<(), Failure> {
        let mut requesting: Vec<&str> = Vec::new();
        for provider in &self.providers {
            let captured = provider
                .needs
                .iter()
                .find(|need| requesting.contains(&need.as_str()));
            Self::refuse_capture(provider, captured)?;
            let reaches = [provider.scope == Scope::Request, captured.is_some()].contains(&true);
            requesting.extend(reaches.then_some(provider.name.as_str()));
        }
        Ok(())
    }

    fn refuse_capture(provider: &CppYonProvider, captured: Option<&String>) -> Result<(), Failure> {
        captured
            .filter(|_| provider.scope == Scope::Singleton)
            .map_or(Ok(()), |name| Err(Self::captured(provider, name)))
    }

    fn captured(singleton: &CppYonProvider, needed: &str) -> Failure {
        CppFailure::coded(
            KyckrCode::of(CppYonController::CODE),
            &singleton.path,
            singleton.at,
            &format!(
                "Singleton dependency graph captures a request-scoped object through {needed}: {name} is a singleton, which is shared, so it cannot keep an object that lives for one request. Make {needed} and the classes it needs singletons, or give {name} [[Lifetime(\"request\")]]",
                name = singleton.name
            ),
        )
    }

    fn check_transient(&self) -> Result<(), Failure> {
        let hooked = self
            .providers
            .iter()
            .any(|provider| !provider.hooks.is_empty());
        let transient = self
            .providers
            .iter()
            .find(|provider| provider.scope == Scope::Transient);
        let refused = transient.filter(|_| hooked);
        refused.map_or(Ok(()), |provider| {
            Err(CppFailure::coded(
                KyckrCode::of(CppYonController::CODE),
                &provider.path,
                provider.at,
                Self::TRANSIENT_EVENTS,
            ))
        })
    }
}
