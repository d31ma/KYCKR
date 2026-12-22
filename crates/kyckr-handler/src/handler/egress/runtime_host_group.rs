use super::{EgressAddress, RuntimeHostEntry};
use crate::Failure;
use crate::KyckrCode;
use serde_json::json;
use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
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
    local_entries: bool,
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
    const HEX_PREFIX: &'static str = "0x";
    const METADATA: [IpAddr; 4] = [
        IpAddr::V4(Ipv4Addr::new(169, 254, 169, 254)),
        IpAddr::V4(Ipv4Addr::new(169, 254, 170, 2)),
        IpAddr::V4(Ipv4Addr::new(100, 100, 100, 200)),
        IpAddr::V6(Ipv6Addr::new(0xfd00, 0x0ec2, 0, 0, 0, 0, 0, 0x0254)),
    ];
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
            local_entries: false,
        };
        group.checked().ok_or_else(|| Self::failure(name))
    }

    #[must_use]
    pub fn with_local_entries(self) -> Self {
        Self {
            local_entries: true,
            ..self
        }
    }

    pub(super) fn name(&self) -> &str {
        &self.name
    }

    pub(super) fn file(&self) -> &Path {
        &self.file
    }

    pub(super) fn accepts(&self, entries: &[RuntimeHostEntry]) -> bool {
        let keys = entries.iter().map(RuntimeHostEntry::key);
        let distinct = keys.collect::<BTreeSet<_>>().len() == entries.len();
        let each = entries.iter().all(|entry| self.accepts_entry(entry));
        [self.declared, entries.len() <= self.most, distinct, each] == [true; 4]
    }

    pub(super) fn admits(&self, address: IpAddr) -> bool {
        self.public_or_inside(address.to_canonical())
    }

    pub(super) fn admits_marked(&self, address: IpAddr) -> bool {
        let address = address.to_canonical();
        [self.local_entries, Self::is_reachable(address)] == [true, true]
    }

    fn is_reachable(address: IpAddr) -> bool {
        let refused = [
            Self::METADATA.contains(&address),
            address.is_unspecified(),
            address.is_multicast(),
        ];
        !refused.contains(&true)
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

    fn accepts_entry(&self, entry: &RuntimeHostEntry) -> bool {
        let host_valid = if entry.is_local() {
            self.accepts_marked_host(entry.host())
        } else {
            self.accepts_plain_host(entry.host())
        };
        [self.ports.contains(&entry.port()), host_valid] == [true, true]
    }

    fn accepts_plain_host(&self, host: &str) -> bool {
        host.parse::<IpAddr>().ok().map_or_else(
            || Self::is_host_name(host),
            |address| self.inside_networks(address),
        )
    }

    fn accepts_marked_host(&self, host: &str) -> bool {
        host.parse::<IpAddr>().ok().map_or_else(
            || [self.local_entries, Self::is_host_name(host)] == [true, true],
            |address| self.admits_marked(address),
        )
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
            !Self::is_number_form(host),
        ];
        checks == [true; 4]
    }

    fn is_number_form(host: &str) -> bool {
        let last = host
            .rsplit(Self::LABEL_SEPARATOR)
            .next()
            .unwrap_or_default();
        let hex = host.split(Self::LABEL_SEPARATOR).any(Self::is_hex_label);
        let digits = last.chars().all(|character| character.is_ascii_digit());
        [digits, hex].contains(&true)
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

    fn is_hex_label(label: &str) -> bool {
        label
            .strip_prefix(Self::HEX_PREFIX)
            .is_some_and(|rest| rest.chars().all(|character| character.is_ascii_hexdigit()))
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
