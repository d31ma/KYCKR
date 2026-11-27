use yckr_core::browser_api_permissions::BrowserApiPermissions;

pub(super) struct AppleBrowserApis;

impl AppleBrowserApis {
    pub(super) const SWIFT: &'static str = concat!(
        include_str!("browser_apis/AppleBrowserApis.swift"),
        include_str!("browser_apis/AppleShareSheet.swift"),
        include_str!("browser_apis/AppleCurrentPosition.swift"),
        include_str!("browser_apis/AppleStorageSpace.swift"),
        include_str!("browser_apis/AppleCodeScanner.swift"),
        include_str!("browser_apis/AppleCodeCapture.swift"),
        include_str!("browser_apis/AppleCodeScannerView.swift"),
        include_str!("browser_apis/AppleMediaCapture.swift"),
        include_str!("browser_apis/AppleCrypto.swift"),
        include_str!("browser_apis/AppleCryptoValues.swift"),
        include_str!("browser_apis/AppleCryptoKey.swift"),
        include_str!("browser_apis/AppleCryptoRefusal.swift"),
        include_str!("browser_apis/AppleKeyStore.swift"),
        include_str!("browser_apis/AppleCallAudio.swift")
    );
    pub(super) const MACOS_SWIFT: &'static str =
        include_str!("browser_apis/AppleRecorderFiles.swift");

    pub(super) fn swift_grants(permissions: &BrowserApiPermissions) -> String {
        serde_json::to_string(permissions.granted()).unwrap_or_else(|_| String::from("[]"))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::AppleBrowserApis;
    use yckr_core::browser_api_permissions::BrowserApiPermissions;
    use yckr_core::native_config::NativeApplication;
    use yckr_core::native_route_index::NativeRouteIndex;

    fn hosts(manifest: &str) -> [String; 2] {
        let root = tempfile::tempdir().expect("project");
        std::fs::create_dir_all(root.path().join("client")).expect("client");
        std::fs::write(root.path().join("client/manifest.json"), manifest).expect("manifest");
        let application = NativeApplication::discover(root.path()).expect("application");
        let index = NativeRouteIndex {
            contract_version: 2,
            entry_route: String::from("/"),
            entry_document: String::from("index.html"),
            routes: Vec::new(),
        };
        let call = crate::native::macos::companion_call(None, None);
        [
            crate::native::macos::swift_source(&application, call, &index),
            crate::native::ios::swift_source(&application, call, &index),
        ]
    }

    #[test]
    fn both_apple_hosts_answer_browser_api_calls_for_the_granted_apis() {
        let granted = hosts(r#"{"tac":{"browserApis":["clipboard","share"]}}"#);
        let nothing = hosts("{}");
        for (source, empty) in granted.iter().zip(&nothing) {
            assert!(source.contains(r#"AppleBrowserApis.shared.granted = ["clipboard","share"]"#));
            assert!(empty.contains("AppleBrowserApis.shared.granted = []"));
            assert!(source.contains("final class AppleBrowserApis"));
            assert!(source.contains("final class AppleShareSheet"));
            assert!(source.contains("final class AppleCurrentPosition"));
            assert!(source.contains("final class AppleCodeScanner"));
            assert!(
                source.contains("case \"browserApi.codeScanner.scan\": scanner.scan(view, reply)")
            );
            assert!(source.contains(
                "if capability.hasPrefix(\"browserApi.\") {\n            AppleBrowserApis.shared.call(capability, request, webView) { replyHandler($0, nil) }"
            ));
            assert!(source.contains("AppleBrowserApis.shared.prepare(view) {"));
            assert!(!source.contains("__NATIVE_BROWSER_API"));
        }
        assert!(granted[0].contains(
            "globalThis.__tachyonBrowserApiBridge = Object.freeze(['clipboard', 'share', 'notifications', 'geolocation', 'codeScanner', 'crypto', 'recorder'])"
        ));
        assert!(granted[1].contains(
            "globalThis.__tachyonBrowserApiBridge = Object.freeze(['clipboard', 'share', 'notifications', 'geolocation', 'codeScanner', 'crypto', 'media'])"
        ));
    }

    #[test]
    fn the_apple_hosts_seal_frame_keys_with_hpke_and_refuse_on_older_systems() {
        let swift = AppleBrowserApis::SWIFT;
        assert!(swift.contains("case \"browserApi.crypto.frameKey\": return try frameKey(values)"));
        assert!(swift.contains("\"browserApi.crypto.frameKey\": 3"));
        assert!(swift.contains(
            "guard #available(macOS 14, iOS 17, *) else { throw AppleCryptoRefusal.unsupported }"
        ));
        assert!(swift.contains("ciphersuite: .P256_SHA256_AES_GCM_256"));
        assert!(swift.contains("let key = try store.found(name).of(\"derive\")"));
    }

    #[test]
    fn the_swift_grants_are_a_string_array() {
        let permissions = BrowserApiPermissions::declared(
            &[String::from("clipboard"), String::from("share")],
            &std::collections::BTreeMap::new(),
        );
        assert_eq!(
            AppleBrowserApis::swift_grants(&permissions),
            "[\"clipboard\",\"share\"]"
        );
        assert_eq!(
            AppleBrowserApis::swift_grants(&BrowserApiPermissions::default()),
            "[]"
        );
    }

    #[test]
    fn the_swift_answers_every_bridged_api_by_its_own_name() {
        for api in ["clipboard", "share", "notifications", "geolocation"] {
            assert!(
                AppleBrowserApis::SWIFT.contains(&format!("\"{api}\"")),
                "{api}"
            );
        }
        assert!(AppleBrowserApis::SWIFT.contains("#if os(macOS)"));
        for source in [
            AppleBrowserApis::SWIFT,
            include_str!("../template/tac-web.js"),
        ] {
            assert!(source.contains("globalThis.__tachyonNotificationPermission"));
            assert!(source.contains("globalThis.__tachyonCameraPresent"));
        }
    }

    #[test]
    fn both_apple_hosts_let_only_their_own_page_capture_the_granted_media() {
        let granted = hosts(
            r#"{"tac":{"browserApis":["microphone","camera"],"application":{"permissions":{"microphone":"Calls","camera":"Video calls"}}}}"#,
        );
        for source in &granted {
            assert!(source.contains("final class AppleMediaCapture"));
            assert!(source.contains(
                "AppleMediaCapture.prepare(configuration, AppleBrowserApis.shared.granted)"
            ));
            assert!(source.contains("requestMediaCapturePermissionFor origin: WKSecurityOrigin"));
            assert!(source.contains(
                "decisionHandler(AppleMediaCapture.decision(origin, type, AppleBrowserApis.shared.granted))"
            ));
            assert!(source.contains("guard Self.isOwnPage(origin) else { return .deny }"));
            assert!(source.contains(
                "origin.protocol == Self.scheme && origin.host == Self.host && origin.port == 0"
            ));
            assert!(
                source.contains("case .cameraAndMicrophone: return [\"camera\", \"microphone\"]")
            );
            assert!(source.contains("view.uiDelegate = self"));
        }
        assert!(granted[1].contains("WKNavigationDelegate, WKUIDelegate {"));
        assert!(granted[1].contains("configuration.allowsInlineMediaPlayback = true"));
    }
}
