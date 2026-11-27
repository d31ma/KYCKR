use yckr_core::browser_api_permissions::BrowserApiPermissions;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct MacOsEntitlements;

impl MacOsEntitlements {
    pub(super) const FILE_NAME: &'static str = "TachyonHost.entitlements";
    pub(super) const LOCATION: &'static str = "com.apple.security.personal-information.location";
    const CAMERA: &'static str = "com.apple.security.device.camera";
    const MICROPHONE: &'static str = "com.apple.security.device.audio-input";
    const HEADER: &'static str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n";
    const FOOTER: &'static str = "</dict>\n</plist>\n";

    pub(super) fn plist(permissions: &BrowserApiPermissions, signed_entries: &str) -> String {
        let granted = [
            ("geolocation", Self::LOCATION),
            ("camera", Self::CAMERA),
            ("microphone", Self::MICROPHONE),
        ];
        let entries: String = granted
            .iter()
            .filter(|(api, _)| permissions.is_granted(api))
            .map(|(_, entitlement)| ["<key>", entitlement, "</key><true/>\n"].concat())
            .collect();
        [Self::HEADER, &entries, signed_entries, Self::FOOTER].concat()
    }
}

#[cfg(test)]
mod tests {
    use super::MacOsEntitlements;
    use std::collections::BTreeMap;
    use yckr_core::browser_api_permissions::BrowserApiPermissions;

    #[test]
    fn an_app_without_grants_asks_for_no_entitlement() {
        let plist = MacOsEntitlements::plist(&BrowserApiPermissions::default(), "");
        assert!(plist.contains("<dict>\n</dict>"), "{plist}");
    }

    #[test]
    fn a_geolocation_grant_adds_the_hardened_runtime_location_entitlement() {
        let mut usage = BTreeMap::new();
        usage.insert(
            String::from("geolocation"),
            String::from("Shows stores near you"),
        );
        let permissions = BrowserApiPermissions::declared(
            &[String::from("geolocation"), String::from("clipboard")],
            &usage,
        );
        let plist = MacOsEntitlements::plist(&permissions, "");
        assert!(
            plist.contains("<key>com.apple.security.personal-information.location</key><true/>"),
            "{plist}"
        );
        assert!(!plist.contains("app-sandbox"), "{plist}");
        assert!(!plist.contains("Shows stores near you"), "{plist}");
    }

    #[test]
    fn a_camera_grant_adds_the_hardened_runtime_camera_entitlement() {
        let permissions =
            BrowserApiPermissions::declared(&[String::from("camera")], &BTreeMap::new());
        let plist = MacOsEntitlements::plist(&permissions, "");
        assert!(
            plist.contains("<key>com.apple.security.device.camera</key><true/>"),
            "{plist}"
        );
        assert!(!plist.contains("location"), "{plist}");
        assert!(!plist.contains("microphone"), "{plist}");
    }

    #[test]
    fn a_microphone_grant_adds_the_hardened_runtime_audio_input_entitlement() {
        let permissions =
            BrowserApiPermissions::declared(&[String::from("microphone")], &BTreeMap::new());
        let plist = MacOsEntitlements::plist(&permissions, "");
        assert!(
            plist.contains("<key>com.apple.security.device.audio-input</key><true/>"),
            "{plist}"
        );
        assert!(!plist.contains("device.camera"), "{plist}");
    }
}
