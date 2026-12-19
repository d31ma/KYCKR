use super::server_method::ServerMethod;
use std::collections::BTreeSet;

pub struct DispatchPaths {
    methods: Vec<ServerMethod>,
}

impl DispatchPaths {
    const HANDLER_CALLS: [&'static str; 5] = [
        ".invoke(",
        ".invoke_socket(",
        ".invoke_streaming_cancellable(",
        "topic_hub.subscribe(",
        "RouteSchema::for_path(",
    ];
    const ROUTE_GUARDS: [&'static str; 2] = ["RouteGuard::refusal(", "RouteGuard::admission("];
    const TOPIC_TYPE: &'static str = "TopicStream";
    const TOPIC_GUARD: &'static str = "Self::refusal(";
    pub const DECLARED_PUBLIC: [(&'static str, &'static str); 5] = [
        ("Middleware::before", "runs the project's middleware"),
        (
            "Middleware::after_decision",
            "runs the project's middleware",
        ),
        ("RouteGuard::invoke", "asks who the caller is"),
        (
            "WorkerRunner::invoke",
            "runs on a schedule, not on a request",
        ),
        ("RouteInvocation::run", "runs from the command line"),
    ];

    pub fn in_sources(sources: &[String]) -> Self {
        let methods = sources
            .iter()
            .flat_map(|source| ServerMethod::all_in(source))
            .collect();
        Self { methods }
    }

    pub fn unguarded(&self) -> Vec<String> {
        let mut unguarded = Vec::new();
        let mut seen = BTreeSet::new();
        let mut pending: Vec<(&ServerMethod, String)> = self
            .open_callers(Self::handler_call)
            .into_iter()
            .map(|method| (method, method.full_name()))
            .collect();
        while let Some((method, path)) = pending.pop() {
            if !seen.insert(method.full_name()) {
                continue;
            }
            if !self.is_called(method) {
                unguarded.push(path.clone());
            }
            for caller in self.open_callers(|caller| caller.call_of(method)) {
                pending.push((caller, format!("{} -> {path}", caller.full_name())));
            }
        }
        unguarded
    }

    fn handler_call(method: &ServerMethod) -> Option<usize> {
        Self::HANDLER_CALLS
            .iter()
            .filter_map(|call| method.position_outside_own_calls(call))
            .min()
    }

    fn first_position(method: &ServerMethod, wanted: &[&str]) -> Option<usize> {
        wanted
            .iter()
            .filter_map(|text| method.position_of(text))
            .min()
    }

    fn is_called(&self, method: &ServerMethod) -> bool {
        self.methods
            .iter()
            .any(|caller| !std::ptr::eq(caller, method) && caller.call_of(method).is_some())
    }

    fn open_callers(&self, call: impl Fn(&ServerMethod) -> Option<usize>) -> Vec<&ServerMethod> {
        self.methods
            .iter()
            .filter(|method| !Self::is_declared_public(method))
            .filter(|method| {
                call(method).is_some_and(|position| !Self::is_guarded_before(method, position))
            })
            .collect()
    }

    fn is_declared_public(method: &ServerMethod) -> bool {
        Self::DECLARED_PUBLIC
            .iter()
            .any(|(declared, _)| *declared == method.full_name())
    }

    fn is_guarded_before(method: &ServerMethod, call: usize) -> bool {
        let route_guard = Self::first_position(method, &Self::ROUTE_GUARDS);
        let topic_guard = (method.type_name == Self::TOPIC_TYPE)
            .then(|| method.position_of(Self::TOPIC_GUARD))
            .flatten();
        [route_guard, topic_guard]
            .iter()
            .flatten()
            .any(|guard| *guard < call)
    }

    pub fn stale_declarations(&self) -> Vec<&'static str> {
        Self::DECLARED_PUBLIC
            .iter()
            .filter(|(declared, _)| {
                !self.methods.iter().any(|method| {
                    method.full_name() == *declared && Self::handler_call(method).is_some()
                })
            })
            .map(|(declared, _)| *declared)
            .collect()
    }

    pub fn methods_with(&self, text: &str) -> Vec<String> {
        self.methods
            .iter()
            .filter(|method| method.position_of(text).is_some())
            .map(ServerMethod::full_name)
            .collect()
    }

    pub fn asks(&self, full_name: &str, question: &str) -> bool {
        self.methods_with(question)
            .iter()
            .any(|name| name == full_name)
    }
}
