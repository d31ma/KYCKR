use super::EgressAddress;
use crate::Failure;
use crate::KyckrCode;
use serde_json::json;
use std::collections::BTreeSet;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use yckr_core::failure::diagnostic;
use yckr_core::safety::{LocalHostName, PrivateHosts};

#[derive(Clone, Debug, Default)]
pub struct RuntimeHostGroup {
    name: String,
    ports: Vec<u16>,
    most: usize,
    networks: PrivateHosts,
    file: PathBuf,
    declared: bool,
}

impl RuntimeHostGroup {
    const SETTING_CODE: u16 = 2220;
    const MOST_PORTS: usize = 16;
    const MOST_HOSTS: usize = 256;
    const MOST_NAME_LENGTH: usize = 253;
    const MOST_LABEL_LENGTH: usize = 63;
    const LABEL_SEPARATOR: char = '.';
    const HYPHEN: char = '-';
    const NETWORK_OWNER: &'static str = "runtime";
    const HINT: &'static str = "An outgoing.runtime group needs a name of lowercase letters and digits, 1 to 16 ports from 1 to 65535, most from 1 to 256, and networks only inside the private ranges that outgoing.private allows.";

    pub fn new(
        name: &str,
        ports: &[u16],
        most: usize,
        networks: &[&str],
        file: PathBuf,
    ) -> Result<Self, Failure> {
        let networks = Self::network_rules(networks).ok_or_else(|| Self::failure(name))?;
        let group = Self {
            name: name.to_owned(),
            ports: ports.to_vec(),
            most,
            networks,
            file,
            declared: true,
        };
        group.checked().ok_or_else(|| Self::failure(name))
    }

    pub(super) fn name(&self) -> &str {
        &self.name
    }

    pub(super) fn file(&self) -> &Path {
        &self.file
    }

    pub(super) fn accepts(&self, entries: &[(String, u16)]) -> bool {
        let distinct = entries.iter().collect::<BTreeSet<_>>().len() == entries.len();
        let each = entries.iter().all(|entry| self.accepts_entry(entry));
        [self.declared, entries.len() <= self.most, distinct, each] == [true; 4]
    }

    pub(super) fn admits(&self, address: IpAddr) -> bool {
        self.public_or_inside(address.to_canonical())
    }

    fn public_or_inside(&self, address: IpAddr) -> bool {
        EgressAddress::is_public(address) || self.inside_networks(address)
    }

    fn checked(self) -> Option<Self> {
        let checks = [
            Self::is_group_name(&self.name),
            (1..=Self::MOST_PORTS).contains(&self.ports.len()),
            !self.ports.contains(&0),
            (1..=Self::MOST_HOSTS).contains(&self.most),
        ];
        (checks == [true; 4]).then_some(self)
    }

    fn accepts_entry(&self, (host, port): &(String, u16)) -> bool {
        let address = host.parse::<IpAddr>().ok();
        let host_valid = address.map_or_else(
            || Self::is_host_name(host),
            |address| self.inside_networks(address),
        );
        [self.ports.contains(port), host_valid] == [true, true]
    }

    fn inside_networks(&self, address: IpAddr) -> bool {
        self.networks
            .admits(Self::NETWORK_OWNER, address.to_canonical())
    }

    fn is_group_name(name: &str) -> bool {
        let characters = name.chars().all(Self::is_group_character);
        [!name.is_empty(), characters] == [true, true]
    }

    fn is_group_character(character: char) -> bool {
        character.is_ascii_lowercase() || character.is_ascii_digit()
    }

    fn is_host_name(host: &str) -> bool {
        let labels = host.split(Self::LABEL_SEPARATOR).all(Self::is_label);
        let checks = [
            host.len() <= Self::MOST_NAME_LENGTH,
            labels,
            !LocalHostName::is_local(host),
        ];
        checks == [true; 3]
    }

    fn is_label(label: &str) -> bool {
        let characters = label.chars().all(Self::is_label_character);
        let edges = [
            label.starts_with(Self::HYPHEN),
            label.ends_with(Self::HYPHEN),
        ];
        let length = (1..=Self::MOST_LABEL_LENGTH).contains(&label.len());
        [length, characters, edges == [false, false]] == [true; 3]
    }

    fn is_label_character(character: char) -> bool {
        character.is_ascii_lowercase() || character.is_ascii_digit() || character == Self::HYPHEN
    }

    fn network_rules(networks: &[&str]) -> Option<PrivateHosts> {
        if networks.is_empty() {
            return Some(PrivateHosts::default());
        }
        let entries = json!([{ "host": Self::NETWORK_OWNER, "networks": networks }]);
        PrivateHosts::parse(Some(&entries), &[Self::NETWORK_OWNER.to_owned()]).ok()
    }

    fn failure(name: &str) -> Failure {
        Failure::one(diagnostic(
            KyckrCode::from_number(Self::SETTING_CODE),
            format!("The outgoing.runtime group {name:?} is wrong."),
            Some(String::from(Self::HINT)),
            None,
        ))
    }
}
