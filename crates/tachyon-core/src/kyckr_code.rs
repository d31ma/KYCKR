use yckr_diagnostics::{DiagnosticCode, Product};

pub struct KyckrCode;

impl KyckrCode {
    #[must_use]
    pub fn of(number: u16) -> DiagnosticCode {
        Product::Kyckr
            .code(number)
            .unwrap_or_else(|| unreachable!())
    }
}
