pub(super) struct GoReservedNames;

impl GoReservedNames {
    pub(super) const NAMES: [&'static str; 22] = [
        "ApplicationEventPublisher",
        "Assert",
        "BodyTooLarge",
        "BrokenRule",
        "CheckRejected",
        "DataSource",
        "DocumentWindow",
        "IdentityCheckFailed",
        "JobProgress",
        "NamedLock",
        "NotSignedIn",
        "OutgoingHostRefusedError",
        "OutgoingHosts",
        "QueueDelivery",
        "RedisTemplate",
        "Relay",
        "RequestRejected",
        "RoleMissing",
        "SocketPeer",
        "SocketSession",
        "UnexpectedError",
        "main",
    ];
    pub(super) const PREFIXES: [&'static str; 9] = [
        "Behavior",
        "Behaviors",
        "NewBehavior",
        "Yon",
        "__Yon",
        "__yon",
        "behavior",
        "kyckr",
        "yon",
    ];

    pub(super) fn reserved_as(name: &str) -> Option<String> {
        Self::exact(name).or_else(|| Self::prefixed(name))
    }

    fn exact(name: &str) -> Option<String> {
        Self::NAMES
            .contains(&name)
            .then(|| format!("the name '{name}'"))
    }

    fn prefixed(name: &str) -> Option<String> {
        Self::PREFIXES
            .into_iter()
            .find(|prefix| Self::starts_a_word(name, prefix))
            .map(|prefix| format!("all names that start with '{prefix}'"))
    }

    fn starts_a_word(name: &str, prefix: &str) -> bool {
        name.strip_prefix(prefix)
            .and_then(|rest| rest.chars().next())
            .is_some_and(|letter| !letter.is_lowercase())
    }
}
