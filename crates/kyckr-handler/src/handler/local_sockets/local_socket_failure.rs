use crate::{Failure, KyckrCode};
use yckr_core::failure::diagnostic;

pub(super) struct LocalSocketFailure;

impl LocalSocketFailure {
    const DECLARATION: u16 = 2244;
    const UNDECLARED: u16 = 2245;
    const PROPERTY: &'static str = "outgoing.sockets";
    const DECLARATION_HINT: &'static str = "Write one named socket in server/application.json, such as \"outgoing\": {\"sockets\": {\"engine\": {\"path\": \"/run/engine/engine.sock\"}}} (ADR 0171).";
    const UNDECLARED_HINT: &'static str = "A handler may use only the socket name that outgoing.sockets in server/application.json declares (ADR 0171).";

    pub(super) fn declaration(rule: &str) -> Failure {
        Self::build(
            Self::DECLARATION,
            format!("{} {rule}.", Self::PROPERTY),
            Self::DECLARATION_HINT,
        )
    }

    pub(super) fn undeclared(name: &str) -> Failure {
        Self::build(
            Self::UNDECLARED,
            format!("The local socket {name:?} is not declared."),
            Self::UNDECLARED_HINT,
        )
    }

    fn build(code: u16, message: String, hint: &str) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(code),
            message,
            Some(hint.to_owned()),
            None,
        ))
    }
}
