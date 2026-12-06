use clap::ValueEnum;
use yckr_contracts::HttpMethod;

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
pub enum CliHttpMethod {
    Delete,
    Get,
    Head,
    Options,
    Patch,
    Post,
    Put,
}

impl From<CliHttpMethod> for HttpMethod {
    fn from(method: CliHttpMethod) -> Self {
        match method {
            CliHttpMethod::Delete => Self::Delete,
            CliHttpMethod::Get => Self::Get,
            CliHttpMethod::Head => Self::Head,
            CliHttpMethod::Options => Self::Options,
            CliHttpMethod::Patch => Self::Patch,
            CliHttpMethod::Post => Self::Post,
            CliHttpMethod::Put => Self::Put,
        }
    }
}
