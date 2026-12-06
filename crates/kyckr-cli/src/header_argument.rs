use std::str::FromStr;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeaderArgument {
    pub(crate) name: String,
    pub(crate) value: String,
}

impl FromStr for HeaderArgument {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let Some((name, value)) = value.split_once('=') else {
            return Err(String::from("header must use name=value"));
        };
        if name.is_empty() {
            return Err(String::from("header name cannot be empty"));
        }
        Ok(Self {
            name: String::from(name),
            value: String::from(value),
        })
    }
}
