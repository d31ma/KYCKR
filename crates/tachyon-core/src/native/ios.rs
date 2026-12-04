use super::compiler::NativeBuildOptions;
use super::host::{
    GeneratedHost, first_line, run_tool, stage_application, write, write_host_source,
};
use super::ios_destination::IosDestination;
use super::ios_device_build::IosDeviceBuild;
use super::ios_rust_library::IosRustLibrary;
use super::ios_window_controls::IosWindowControls;
use super::ios_window_settings::IosWindowSettings;
use super::macos::MacOsHostGenerator;
use super::native_reproducibility::NativeReproducibility;
use super::swift_compile_inputs::SwiftCompileInputs;
use crate::Failure;
use crate::KyckrCode;
use crate::native::rust_companion_output::RustCompanionOutput;
use std::path::{Path, PathBuf};
use yckr_contracts::NativeTarget;
use yckr_core::native_config::NativeApplication;
use yckr_core::native_route_index::NativeRouteIndex;
use yckr_core::system_version::SystemVersion;
use yckr_core::xml_escape::xml_escape;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct IosHostGenerator;

impl IosHostGenerator {
    const FRAMEWORK_ARGUMENTS: [&str; 6] = [
        "-framework",
        "UIKit",
        "-framework",
        "SwiftUI",
        "-framework",
        "WebKit",
    ];

    pub(super) async fn generate(
        application: &NativeApplication,
        index: &NativeRouteIndex,
        companions: &[super::registry::NativeCompanionInput],
        web_bundle: &Path,
        stage: &Path,
        options: &NativeBuildOptions,
    ) -> Result<GeneratedHost, Failure> {
        let destination = IosDestination::of(options);
        let bundle = stage.join(format!("{}.app", application.executable_name));
        stage_application(index, web_bundle, stage, &bundle)?;

        let companion = super::macos::stage_swift_companion(
            companions,
            stage,
            application.outgoing.yon_origin(),
        )?;
        let rust_companion = super::rust::RustCompanion::stage_for_host(
            companions,
            stage,
            application,
            crate::native::rust::linkage::Linkage::Static,
        )?;
        let call = super::macos::companion_call(companion.as_deref(), rust_companion.as_deref());
        let swift_path = stage.join("project").join("TachyonHost.swift");
        let pages = super::development_pages::DevelopmentPages::serving(
            options.development_origin.as_ref(),
        );
        write_host_source(
            &swift_path,
            &swift_source_serving(application, call, index, pages),
        )?;
        let icons = stage_icons(application, web_bundle, &bundle, destination.signed).await?;
        let platform = destination.plist_keys("");
        let entitlements =
            super::ios_entitlements::IosEntitlements::write(application, &stage.join("project"))?;
        write(
            &bundle.join("Info.plist"),
            info_plist(application, &icons, &platform).as_bytes(),
        )?;
        if !options.package {
            return Ok(GeneratedHost::not_packaged(PathBuf::from(
                "project/TachyonHost.swift",
            )));
        }

        let device = IosDeviceBuild::prepare(application, destination).await?;
        let executable = bundle.join(&application.executable_name);
        let deployment = application.minimum_system.floor(NativeTarget::Ios);
        let project = stage.join("project");
        let library = IosRustLibrary::compile(
            application,
            rust_companion.as_deref(),
            destination,
            &project,
        )
        .await?;
        let simulator_entitlements = entitlements.as_deref().filter(|_| !destination.signed);
        let entitlement_sections =
            super::ios_entitlements::IosEntitlements::simulator_sections(simulator_entitlements)
                .await?;
        let swift_version = compile_swift(
            &swift_path,
            (companion.as_deref(), library.as_ref()),
            destination,
            deployment,
            (&executable, &entitlement_sections),
        )
        .await?;
        super::ios_launch_screen::IosLaunchScreen::compile(
            &application.window,
            &project,
            &bundle,
            (destination.sdk, deployment),
        )
        .await?;
        let application_bundle =
            IosDeviceBuild::finish(device, application, web_bundle, stage, &bundle).await?;
        Ok(GeneratedHost {
            application_bundle,
            toolchain_name: String::from("swift"),
            toolchain_version: swift_version,
        })
    }
}

async fn compile_swift(
    source: &Path,
    (companion, library): (Option<&Path>, Option<&RustCompanionOutput>),
    destination: IosDestination,
    deployment: SystemVersion,
    (executable, linker_arguments): (&Path, &[String]),
) -> Result<String, Failure> {
    if !cfg!(target_os = "macos") {
        return Err(native_tool_failure(
            KyckrCode::of(1605),
            "The iOS host requires an Apple macOS build machine with Xcode.",
        ));
    }
    let version_output = run_tool(
        "/usr/bin/xcrun",
        &["--sdk", destination.sdk, "swiftc", "--version"],
    )
    .await?;
    let version = first_line(&version_output, "Swift unknown");
    let archive = library.map(|compiled| compiled.library.as_path());
    let inputs = SwiftCompileInputs::of(source, companion, archive, executable)?;
    let triple = destination.triple(deployment);
    let mut arguments = vec![
        "--sdk",
        destination.sdk,
        "swiftc",
        "-parse-as-library",
        "-O",
        "-target",
        &triple,
    ];
    arguments.extend(IosHostGenerator::FRAMEWORK_ARGUMENTS);
    arguments.extend(NativeReproducibility::SWIFT_ARGUMENTS);
    arguments.extend(inputs.arguments());
    let native_arguments = library
        .into_iter()
        .flat_map(|compiled| compiled.native_libraries.arguments.iter())
        .map(String::as_str);
    arguments.extend(native_arguments);
    arguments.extend(linker_arguments.iter().map(String::as_str));
    NativeReproducibility::run_tool_in("/usr/bin/xcrun", &arguments, Some(&inputs.folder)).await?;
    Ok(version)
}

async fn stage_icons(
    application: &NativeApplication,
    web_bundle: &Path,
    bundle: &Path,
    signed: bool,
) -> Result<Vec<String>, Failure> {
    let Some(source) = application
        .largest_icon()
        .filter(|_| [super::apple_icons::AppleIcons::can_convert(), signed] == [true, false])
    else {
        return Ok(Vec::new());
    };
    let origin = web_bundle.join(source.trim_start_matches('/'));
    if !origin.is_file() {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for (points, scale) in [(60u32, 2u32), (60, 3), (76, 2), (83, 2), (29, 2), (40, 2)] {
        let pixels = points * scale;
        let name = format!("AppIcon{points}x{points}@{scale}x.png");
        run_tool(
            "sips",
            &[
                "-z",
                &pixels.to_string(),
                &pixels.to_string(),
                &origin.to_string_lossy(),
                "--out",
                &bundle.join(&name).to_string_lossy(),
            ],
        )
        .await?;
        names.push(name);
    }
    Ok(names)
}

fn icon_block(icons: &[String]) -> String {
    if icons.is_empty() {
        return String::new();
    }
    let mut files = String::new();
    for name in icons {
        files.push_str("<string>");
        files.push_str(name);
        files.push_str("</string>");
    }
    format!(
        "\n<key>CFBundleIcons</key><dict><key>CFBundlePrimaryIcon</key><dict>\
         <key>CFBundleIconFiles</key><array>{files}</array>\
         </dict></dict>"
    )
}

pub(super) fn info_plist(
    application: &NativeApplication,
    icons: &[String],
    platform: &str,
) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleDevelopmentRegion</key><string>en</string>
<key>CFBundleDisplayName</key><string>{name}</string>
<key>CFBundleExecutable</key><string>{executable}</string>
<key>CFBundleIdentifier</key><string>{identifier}</string>{icon_block}
<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
<key>CFBundleName</key><string>{name}</string>{location}
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>{version}</string>{url_types}
<key>CFBundleVersion</key><string>{build}</string>{platform}
<key>MinimumOSVersion</key><string>{deployment}</string>
<key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>
{scene_manifest}
{launch_screen}{window}
</dict></plist>
"#,
        scene_manifest = IosHostGenerator::SCENE_MANIFEST,
        name = xml_escape(&application.name),
        executable = application.executable_name,
        identifier = application.application_id,
        version = application.version,
        build = application.build,
        deployment = application.minimum_system.floor(NativeTarget::Ios),
        icon_block = icon_block(icons),
        location = [
            application.permissions.location_plist_entries(
                &yckr_core::browser_api_permissions::BrowserApiPermissions::IOS_LOCATION_KEYS
            ),
            application.permissions.camera_plist_entries(),
            application.permissions.microphone_plist_entries(),
            application.permissions.local_network_plist_entries(),
            String::from(application.media.plist_entries()),
        ]
        .concat(),
        url_types = application
            .links
            .url_types_plist(&application.application_id),
        launch_screen = super::ios_launch_screen::IosLaunchScreen::plist_entry(&application.window),
        window = IosWindowSettings::plist_entries(&application.window),
    )
}

#[cfg(test)]
pub(super) fn swift_source(
    application: &NativeApplication,
    companion_call: &str,
    index: &NativeRouteIndex,
) -> String {
    swift_source_serving(
        application,
        companion_call,
        index,
        super::development_pages::DevelopmentPages::none(),
    )
}

pub(super) fn swift_source_serving(
    application: &NativeApplication,
    companion_call: &str,
    index: &NativeRouteIndex,
    pages: super::development_pages::DevelopmentPages<'_>,
) -> String {
    let rust = usize::from(companion_call.contains("tacRustInvoke"));
    let rust_shim = ["", MacOsHostGenerator::RUST_SHIM][rust];
    let framed = IosHostGenerator::with_file_picker(application, companion_call)
        .replace(
            "__TACHYON_JSON_REQUEST__",
            MacOsHostGenerator::APPLE_JSON_REQUEST,
        )
        .replace("__DEVELOPMENT_PAGES__", &pages.swift())
        .replace(
            "__NATIVE_BROWSER_APIS__",
            super::apple_browser_apis::AppleBrowserApis::SWIFT,
        )
        .replace(
            "__NATIVE_SHIM__",
            &format!(
                "{}{}",
                super::host::native_shim(
                    &IosWindowControls::page_window(&application.window),
                    yckr_contracts::NativeTarget::Ios,
                ),
                application.window.title_bar.mobile_page_script()
            ),
        )
        .replace(
            "__IOS_WINDOW_CONTROLS__",
            &format!(
                "{}{}",
                IosWindowControls::bridge_cases(&application.window),
                IosWindowSettings::bridge_case(&application.window)
            ),
        )
        .replace(
            "__IOS_WINDOW_SETTINGS__",
            &IosWindowSettings::swift(&application.window),
        )
        .replace(
            "__NATIVE_CAPABILITY_REGISTER__",
            MacOsHostGenerator::capability_registration(companion_call),
        )
        .replace("__TACHYON_COMPANION_CALL__", companion_call)
        .replace(
            "__TACHYON_COMPANION_EMIT__",
            super::macos::companion_emit(companion_call),
        )
        .replace("__TACHYON_RUST_SHIM__", rust_shim)
        .replace(
            "__NATIVE_APPLICATION_START__",
            ["", IosHostGenerator::APPLICATION_START][rust],
        )
        .replace(
            "__NATIVE_APPLICATION_STOP__",
            ["", IosHostGenerator::APPLICATION_STOP][rust],
        )
        .replace(
            "__NATIVE_MENU_CALLS__",
            super::mac_os_menu_action_source::MacOsMenuActionSource::swift_calls(
                &application.menus,
                rust == 1,
            ),
        )
        .replace(
            "__NATIVE_APPLICATION_STATE__",
            include_str!("AppleApplicationState.swift"),
        )
        .replace(
            "__NATIVE_MENUS__",
            &[
                include_str!("menus/IosMenuRoute.swift"),
                include_str!("menus/IosMenus.swift"),
            ]
            .join("\n"),
        );
    let menu_routes = super::mobile_menu_source::MobileMenuSource::swift_routes(&application.menus);
    let grants = yckr_core::quoted_string_escape::quoted_string_escape(
        &serde_json::to_string(&application.native_capabilities)
            .unwrap_or_else(|_| String::from("[]")),
    );
    MacOsHostGenerator::apple_authored_values(
        &framed,
        application,
        index,
        &[
            ("__NATIVE_MENU_ROUTES__", &menu_routes),
            ("__NATIVE_GRANTS__", &grants),
            ("__MEDIA_BACKGROUND__", application.media.page_script()),
        ],
    )
}

#[cfg(all(test, target_os = "macos"))]
pub(super) async fn link_swift(
    source: &Path,
    library: &RustCompanionOutput,
    destination: IosDestination,
    executable: &Path,
) -> Result<String, Failure> {
    let deployment = yckr_core::target_floor::TargetFloor::of(NativeTarget::Ios).base;
    compile_swift(
        source,
        (None, Some(library)),
        destination,
        deployment,
        (executable, &[]),
    )
    .await
}

#[cfg(test)]
pub(super) const fn host_source() -> &'static str {
    IosHostGenerator::SWIFT_HOST
}

impl IosHostGenerator {
    fn with_file_picker(application: &NativeApplication, companion_call: &str) -> String {
        IosHostGenerator::SWIFT_HOST
            .replace(
                "__NATIVE_CAPABILITY_MODELS__",
                [MacOsHostGenerator::CAPABILITY_MODELS, ""]
                    [usize::from(companion_call.contains("tacNativeInvoke"))],
            )
            .replace(
                "__NATIVE_FILE_PICKER__",
                include_str!("capabilities/IosFilePicker.swift"),
            )
            .replace(
                "__NATIVE_CAPABILITY_ROUTE__",
                include_str!("capabilities/IosCapabilityRoute.swift"),
            )
            .replace(
                "__NATIVE_FILE_PICKER_GRANTED__",
                &application
                    .native_capabilities
                    .iter()
                    .any(|grant| grant == "filePicker")
                    .to_string(),
            )
    }

    const SCENE_MANIFEST: &str = "<key>UIApplicationSceneManifest</key><dict>\
        <key>UIApplicationSupportsMultipleScenes</key><false/>\
        <key>UISceneConfigurations</key><dict>\
        <key>UIWindowSceneSessionRoleApplication</key><array><dict>\
        <key>UISceneConfigurationName</key><string>Default Configuration</string>\
        <key>UISceneDelegateClassName</key><string>TachyonSceneDelegate</string>\
        </dict></array></dict></dict>";
    const APPLICATION_START: &str = "guard tacRustNativeApplicationStart() else { Telemetry.shared.record(\"application.start.failed\"); exit(EXIT_FAILURE) }";
    const APPLICATION_STOP: &str = "tacRustNativeApplicationShutdown()";
    const SWIFT_HOST: &str = r##"import Foundation
import UIKit
import UniformTypeIdentifiers
import WebKit

__NATIVE_CAPABILITY_MODELS__
__NATIVE_FILE_PICKER__
__NATIVE_CAPABILITY_ROUTE__
__TACHYON_RUST_SHIM__
__TACHYON_JSON_REQUEST__
__NATIVE_BROWSER_APIS__

private let tachyonEntryDocument = "__ENTRY_DOCUMENT__"
private let tachyonRouteDocuments: [String: String] = __ROUTE_DOCUMENTS__
__NATIVE_DEEP_LINKS__

private func tachyonRoute(_ path: String) -> String? {
    guard path.utf8.count <= 2048, !path.contains("\\"), !path.split(separator: "/").contains("..") else { return nil }
    if tachyonRouteDocuments[path] != nil { return path }
    if let document = tachyonRouteDocuments.first(where: { "/" + $0.value == path }) { return document.key }
    let parts = path.split(separator: "/")
    let patterns = tachyonRouteDocuments.keys.sorted {
        let a = $0.split(separator: "/").filter { !$0.hasPrefix("_") }.count
        let b = $1.split(separator: "/").filter { !$0.hasPrefix("_") }.count
        return a == b ? $0 < $1 : a > b
    }
    for route in patterns {
        let expected = route.split(separator: "/")
        if expected.count == parts.count && zip(expected, parts).allSatisfy({ $0.0.hasPrefix("_") || $0.0 == $0.1 }) { return route }
    }
    return nil
}

private func tachyonDocument(_ path: String) -> String? {
    if let route = tachyonRoute(path) { return tachyonRouteDocuments[route] }
    let parts = path.split(separator: "/")
    guard parts.count > 1 else { return nil }
    for count in stride(from: parts.count - 1, through: 1, by: -1) {
        let prefix = "/" + parts.prefix(count).joined(separator: "/")
        if let route = tachyonRoute(prefix), route.contains("/_"), let document = tachyonRouteDocuments[route] {
            let directory = (document as NSString).deletingLastPathComponent
            return directory + "/" + parts.dropFirst(count).joined(separator: "/")
        }
    }
    return nil
}

@MainActor
private final class Telemetry {
    static let shared = Telemetry()
    var route = "__ENTRY_ROUTE__"

    func record(_ event: String) {
        let allowed = String(event.prefix(128))
        let directory = FileManager.default.urls(for: .libraryDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("Logs/Tachyon", isDirectory: true)
        try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let url = directory.appendingPathComponent("__BUNDLE_ID__.jsonl")
        let entry = "{\"event\":\"" + allowed + "\",\"route\":\"" + String(route.prefix(256)) + "\"}\n"
        guard let data = entry.data(using: .utf8) else { return }
        if !FileManager.default.fileExists(atPath: url.path) {
            FileManager.default.createFile(atPath: url.path, contents: data)
        } else if let handle = try? FileHandle(forWritingTo: url) {
            try? handle.seekToEnd()
            try? handle.write(contentsOf: data)
            try? handle.close()
        }
    }
}

__DEVELOPMENT_PAGES__

private final class TachyonAssetSchemeHandler: NSObject, WKURLSchemeHandler {
    static let shared = TachyonAssetSchemeHandler()

    func webView(_ webView: WKWebView, start task: WKURLSchemeTask) {
        if IosCapabilityRoute.start(webView, task) { return }
        guard let url = task.request.url,
              url.scheme == "tachyon-app",
              url.host == "bundle", url.port == nil, url.user == nil, url.password == nil,
              let resources = Bundle.main.resourceURL
        else {
            task.didFailWithError(NSError(domain: "TachyonAsset", code: 1))
            return
        }
        let root = resources.appendingPathComponent("WebBundle").standardizedFileURL
        var path = url.path.trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        if let document = tachyonDocument(url.path) { path = document }
        if TacDevelopmentPages.start(task, path, "__CONTENT_SECURITY_POLICY__") { return }
        var file = root.appendingPathComponent(path).standardizedFileURL
        var isDirectory: ObjCBool = false
        if !FileManager.default.fileExists(atPath: file.path, isDirectory: &isDirectory)
            || isDirectory.boolValue {
            file = root.appendingPathComponent(path)
                .appendingPathComponent("index.html").standardizedFileURL
        }
        file = file.resolvingSymlinksInPath()
        guard !path.split(separator: "/").contains(".."),
              file.path.hasPrefix(root.resolvingSymlinksInPath().path + "/"),
              let attributes = try? FileManager.default.attributesOfItem(atPath: file.path),
              let size = attributes[.size] as? NSNumber, size.uint64Value <= 16 * 1024 * 1024,
              let data = try? Data(contentsOf: file)
        else {
            task.didFailWithError(NSError(domain: "TachyonAsset", code: 2))
            return
        }
        let response = HTTPURLResponse(
            url: url,
            statusCode: 200,
            httpVersion: "HTTP/1.1",
            headerFields: [
                "Content-Type": TachyonAssetSchemeHandler.mimeType(file.pathExtension),
                "Content-Length": String(data.count),
                "Content-Security-Policy": "__CONTENT_SECURITY_POLICY__",
                "X-Content-Type-Options": "nosniff",
            ]
        )
        guard let response else {
            task.didFailWithError(NSError(domain: "TachyonAsset", code: 3))
            return
        }
        task.didReceive(response)
        task.didReceive(data)
        task.didFinish()
    }

    func webView(_ webView: WKWebView, stop task: WKURLSchemeTask) {
        IosCapabilityRoute.stop(task)
        TacDevelopmentPages.stop(task)
    }

    private static func mimeType(_ extensionName: String) -> String {
        switch extensionName.lowercased() {
        case "html": return "text/html"
        case "css": return "text/css"
        case "js", "mjs": return "text/javascript"
        case "json", "map": return "application/json"
        case "svg": return "image/svg+xml"
        case "png": return "image/png"
        case "jpg", "jpeg": return "image/jpeg"
        case "webp": return "image/webp"
        case "woff2": return "font/woff2"
        case "wasm": return "application/wasm"
        default: return "application/octet-stream"
        }
    }
}


@MainActor
private final class NativeBridge: NSObject, WKScriptMessageHandlerWithReply {
    static let shared = NativeBridge()
    weak var webView: WKWebView?

    func userContentController(
        _ controller: WKUserContentController,
        didReceive message: WKScriptMessage,
        replyHandler: @escaping (Any?, String?) -> Void
    ) {
        guard message.frameInfo.isMainFrame,
              message.frameInfo.request.url?.scheme == "tachyon-app",
              message.frameInfo.request.url?.host == "bundle",
              message.frameInfo.request.url?.port == nil, message.frameInfo.request.url?.user == nil,
              message.frameInfo.request.url?.password == nil,
              let body = message.body as? [String: Any],
              let capability = body["capability"] as? String
        else {
            replyHandler(nil, "malformed host call")
            return
        }
        let payload = body["payload"] as? String ?? "{}"
        if capability.hasPrefix(AppleBrowserApis.cryptoPrefix) {
            AppleBrowserApis.shared.crypto(capability, payload) { replyHandler($0, nil) }
            return
        }
        guard capability.utf8.count <= 64,
              let request = tachyonParseJSONRequest(payload) else {
            replyHandler(nil, "invalid or oversized host call"); return
        }
        if capability == "companion.invoke" {
            guard let operation = request["op"] as? String,
                  ["init", "get", "set", "call", "event", "dispose"].contains(operation),
                  let path = message.frameInfo.request.url?.path,
                  let route = tachyonRoute(path), request["route"] as? String == route else {
                replyHandler(nil, "companion route does not belong to this page"); return
            }
        }
        if capability.hasPrefix("browserApi.") {
            AppleBrowserApis.shared.call(capability, request, webView) { replyHandler($0, nil) }
            return
        }
        guard let canonicalPayload = tachyonCanonicalJSONRequest(request) else {
            replyHandler(nil, "invalid or oversized host call"); return
        }
        if capability.hasPrefix("filePicker.") {
            IosFilePicker.shared.call(String(capability.dropFirst(11)), request) { replyHandler($0, nil) }
            return
        }
        replyHandler(handle(capability, canonicalPayload), nil)
    }

    fileprivate func handle(_ capability: String, _ payload: String) -> String {
        if capability.hasPrefix("filePicker."), let request = tachyonParseJSONRequest(payload) {
            return IosFilePicker.shared.callNow(String(capability.dropFirst(11)), request)
        }
        let data = payload.data(using: .utf8) ?? Data()
        let parsed = (try? JSONSerialization.jsonObject(with: data)) as? [String: Any] ?? [:]
        switch capability {
__IOS_WINDOW_CONTROLS__
        case "companion.invoke":
            return __TACHYON_COMPANION_CALL__
        case "route.open":
            let route = String((parsed["route"] as? String ?? "/").prefix(256))
            Telemetry.shared.route = route
            webView?.evaluateJavaScript("location.assign(\(NativeBridge.jsonString(route)))")
            Telemetry.shared.record("route.opened")
        default:
            return "{\"ok\":false,\"error\":\"ios host does not implement capability '\(NativeBridge.safeName(capability))'\"}"
        }
        return "{\"ok\":true,\"value\":{}}"
    }

    private static func jsonString(_ value: String) -> String {
        let data = (try? JSONSerialization.data(withJSONObject: [value])) ?? Data("[\"/\"]".utf8)
        let text = String(data: data, encoding: .utf8) ?? "[\"/\"]"
        return String(text.dropFirst().dropLast())
    }

    private static func safeName(_ value: String) -> String {
        let allowed = value.prefix(64).filter { character in
            character.isLetter || character.isNumber || character == "." || character == "_" || character == "-"
        }
        return allowed.isEmpty ? "unnamed" : String(allowed)
    }
}

private let TACHYON_NATIVE_SHIM = #"""
__NATIVE_SHIM__
"""#

__NATIVE_APPLICATION_STATE__

__IOS_WINDOW_SETTINGS__

__NATIVE_MENUS__

__NATIVE_MENU_CALLS__

private func tachyonRelayPublish(_ payload: String) {
    guard let quoted = try? JSONSerialization.data(withJSONObject: payload, options: [.fragmentsAllowed]),
          let literal = String(data: quoted, encoding: .utf8) else { return }
    Task { @MainActor in
        NativeBridge.shared.webView?.evaluateJavaScript(
            "globalThis.__tachyonCompanionPublish(JSON.parse(" + literal + "))")
    }
}

private final class RootViewController: UIViewController, WKNavigationDelegate, WKUIDelegate {
    private var webView: WKWebView?
    var launchTarget: String?

    override var prefersStatusBarHidden: Bool { IosWindowSettings.fullscreen }
    override var prefersHomeIndicatorAutoHidden: Bool { IosWindowSettings.fullscreen }
    override var preferredStatusBarStyle: UIStatusBarStyle { IosWindowSettings.statusBarStyle }

    override func viewSafeAreaInsetsDidChange() {
        super.viewSafeAreaInsetsDidChange()
        IosWindowSettings.publish(view, webView)
    }

    func open(_ target: String) {
        guard let url = URL(string: target) else { return }
        Telemetry.shared.record("link.opened")
        guard let view = webView else { launchTarget = target; return }
        view.load(URLRequest(url: url))
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        Telemetry.shared.record("controller.created")
        let configuration = WKWebViewConfiguration()
        configuration.setURLSchemeHandler(TachyonAssetSchemeHandler.shared, forURLScheme: "tachyon-app")
        configuration.websiteDataStore = .default()
        AppleMediaCapture.prepare(configuration, AppleBrowserApis.shared.granted)
        configuration.userContentController.addUserScript(
            WKUserScript(
                source: TACHYON_NATIVE_SHIM + "\nglobalThis.__tachyonNativeFilePicker = true; globalThis.__tachyonNativeFilePickerRoute = true; globalThis.__tachyonNativeGrants = __NATIVE_GRANTS__; __MEDIA_BACKGROUND__",
                injectionTime: .atDocumentStart,
                forMainFrameOnly: true
            )
        )
        configuration.userContentController.addScriptMessageHandler(
            NativeBridge.shared, contentWorld: .page, name: "tachyon"
        )
        let view = WKWebView(frame: .zero, configuration: configuration)
        view.navigationDelegate = self
        view.uiDelegate = self
        view.allowsBackForwardNavigationGestures = true
        view.accessibilityIdentifier = "tachyon-application"
        view.translatesAutoresizingMaskIntoConstraints = false
        IosWindowSettings.prepare(self.view, view)
        self.view.addSubview(view)
        NSLayoutConstraint.activate([
            view.topAnchor.constraint(equalTo: IosWindowSettings.topAnchor(self.view)),
            view.bottomAnchor.constraint(equalTo: self.view.bottomAnchor),
            view.leadingAnchor.constraint(equalTo: self.view.leadingAnchor),
            view.trailingAnchor.constraint(equalTo: self.view.trailingAnchor),
        ])
        webView = view
        NativeBridge.shared.webView = view
        IosFilePicker.shared.presenter = self
        __TACHYON_COMPANION_EMIT__
        let first = launchTarget.flatMap { URL(string: $0) } ?? URL(string: "tachyon-app://bundle/" + tachyonEntryDocument)!
        launchTarget = nil
        AppleBrowserApis.shared.prepare(view) {
            view.load(URLRequest(url: first))
        }
        Telemetry.shared.record("bridge.ready")
    }

    override var keyCommands: [UIKeyCommand]? {
        IosMenus.shortcuts()
    }

    @objc func openMenuRoute(_ command: UICommand) {
        guard let url = IosMenus.destination(command) else { return }
        Telemetry.shared.record("menu.opened")
        webView?.load(URLRequest(url: url))
    }

    @objc func runMenuAction(_ command: UICommand) {
        guard let action = IosMenus.action(command, webView), tachyonMenuPerform(action.id) else {
            Telemetry.shared.record("menu.refused")
            return
        }
        Telemetry.shared.record("menu.action")
    }

    override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool {
        guard action == #selector(runMenuAction(_:)) else { return super.canPerformAction(action, withSender: sender) }
        return (sender as? UICommand).flatMap { (command: UICommand) -> IosMenuRoute? in IosMenus.action(command, webView) } != nil
    }

    override func validate(_ command: UICommand) {
        super.validate(command)
        guard command.action == #selector(runMenuAction(_:)), IosMenus.action(command, webView) == nil else { return }
        command.attributes.insert(.disabled)
    }

    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction, decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        guard let url = action.request.url else { decisionHandler(.cancel); return }
        if url.scheme == "tachyon-app" && url.host == "bundle" && url.port == nil && url.user == nil && url.password == nil { decisionHandler(.allow); return }
        decisionHandler(.cancel)
        let scheme = url.scheme?.lowercased() ?? ""
        let web = ["https", "http"].contains(scheme) && url.host?.isEmpty == false && url.user == nil && url.password == nil
        let mail = scheme == "mailto" && url.absoluteString.count > "mailto:".count
        if action.targetFrame?.isMainFrame != false && (web || mail) {
            UIApplication.shared.open(url)
        }
    }

    func webView(_ webView: WKWebView, requestMediaCapturePermissionFor origin: WKSecurityOrigin, initiatedByFrame frame: WKFrameInfo, type: WKMediaCaptureType, decisionHandler: @escaping @MainActor (WKPermissionDecision) -> Void) {
        decisionHandler(AppleMediaCapture.decision(origin, type, AppleBrowserApis.shared.granted))
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        Telemetry.shared.record("controller.mounted")
        Telemetry.shared.record("controller.active")
        AppleApplicationState.shared.post()
    }

    func webView(_ webView: WKWebView, didStartProvisionalNavigation navigation: WKNavigation!) {
        tachyonDisposeCompanions()
        IosFilePicker.shared.disposeAll()
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
        Telemetry.shared.record("route.failed")
    }
}

@UIApplicationMain
private final class AppDelegate: UIResponder, UIApplicationDelegate {
    func application(
        _ application: UIApplication,
        didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
        AppleBrowserApis.shared.granted = __NATIVE_BROWSER_API_GRANTS__
        IosFilePicker.shared.granted = __NATIVE_FILE_PICKER_GRANTED__
        __NATIVE_CAPABILITY_REGISTER__
        __NATIVE_APPLICATION_START__
        AppleApplicationState.shared.watch([
            UIApplication.didEnterBackgroundNotification: "background",
            UIApplication.willEnterForegroundNotification: "foreground",
            UIScene.didEnterBackgroundNotification: "background",
            UIScene.willEnterForegroundNotification: "foreground",
        ])
        return true
    }

    func application(
        _ application: UIApplication,
        configurationForConnecting session: UISceneSession,
        options: UIScene.ConnectionOptions
    ) -> UISceneConfiguration {
        let configuration = UISceneConfiguration(name: "Default Configuration", sessionRole: session.role)
        configuration.delegateClass = TachyonSceneDelegate.self
        return configuration
    }

    override func buildMenu(with builder: UIMenuBuilder) {
        super.buildMenu(with: builder)
        IosMenus.build(builder)
    }

    func applicationWillTerminate(_ application: UIApplication) {
        tachyonDisposeCompanions()
        __NATIVE_APPLICATION_STOP__
        Telemetry.shared.record("controller.destroyed")
    }
}

@objc(TachyonSceneDelegate)
final class TachyonSceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?
    private var root: RootViewController?

    func scene(
        _ scene: UIScene, willConnectTo session: UISceneSession,
        options connectionOptions: UIScene.ConnectionOptions
    ) {
        guard let windowScene = scene as? UIWindowScene else { return }
        let window = UIWindow(windowScene: windowScene)
        let root = RootViewController()
        if let target = TachyonSceneDelegate.launchTarget(connectionOptions) {
            root.open(target)
        }
        window.rootViewController = root
        window.makeKeyAndVisible()
        self.window = window
        self.root = root
    }

    func scene(_ scene: UIScene, openURLContexts contexts: Set<UIOpenURLContext>) {
        guard let url = contexts.first?.url, let target = TacDeepLink.target(url.absoluteString) else { return }
        root?.open(target)
    }

    func scene(_ scene: UIScene, continue activity: NSUserActivity) {
        guard let target = TachyonSceneDelegate.webTarget(activity) else { return }
        root?.open(target)
    }

    private static func launchTarget(_ options: UIScene.ConnectionOptions) -> String? {
        if let url = options.urlContexts.first?.url { return TacDeepLink.target(url.absoluteString) }
        return options.userActivities.lazy.compactMap(webTarget).first
    }

    private static func webTarget(_ activity: NSUserActivity) -> String? {
        guard activity.activityType == NSUserActivityTypeBrowsingWeb, let url = activity.webpageURL else { return nil }
        return TacDeepLink.target(url.absoluteString)
    }
}

private func tachyonDisposeCompanions() {
    let payload = "{\"op\":\"host-dispose\"}"
    _ = __TACHYON_COMPANION_CALL__
}
"##;
}

#[cfg(test)]
mod tests {
    use super::{SystemVersion, info_plist, swift_source};
    use crate::native::ios_destination::IosDestination;
    use yckr_contracts::NativeTarget;
    use yckr_core::native_config::NativeApplication;

    fn application() -> NativeApplication {
        NativeApplication {
            name: String::from("Native Catalog"),
            executable_name: String::from("NativeCatalog"),
            application_id: String::from("dev.tachyon.native-catalog"),
            version: String::from("1.0.0"),
            build: 1,
            entry_route: String::from("/"),
            icons: Vec::new(),
            window: yckr_core::native_config::WindowConfiguration::default(),
            native_capabilities: Vec::new(),
            menus: yckr_core::native_menu_config::NativeMenuConfig::default(),
            rust: yckr_core::native_rust_project::NativeRustProject::default(),
            outgoing: yckr_core::native_outgoing_hosts::NativeOutgoingHosts::default(),
            permissions: yckr_core::browser_api_permissions::BrowserApiPermissions::default(),
            minimum_system: yckr_core::minimum_system::MinimumSystem::default(),
            description: String::new(),
            tray: None,
            links: yckr_core::native_links::NativeLinks::default(),
            media: yckr_core::media_member::MediaMember::default(),
        }
    }

    fn index() -> yckr_core::native_route_index::NativeRouteIndex {
        yckr_core::native_route_index::NativeRouteIndex {
            contract_version: 2,
            entry_route: String::from("/"),
            entry_document: String::from("index.html"),
            routes: Vec::new(),
        }
    }

    #[test]
    fn a_rust_companion_host_resumes_rust_tasks_and_sends_their_http() {
        let source = swift_source(&application(), "tacRustInvoke(payload)", &index());
        assert!(source.contains("tacRustNativeSetDispatch(dispatch)"));
        assert!(source.contains("TacRustTasks.install()"));
        let swift = swift_source(&application(), "tacNativeInvoke(payload)", &index());
        assert!(!swift.contains("TacRustTasks"));
    }

    #[test]
    fn an_entry_route_that_looks_like_a_placeholder_stays_text() {
        let mut routed = index();
        routed.entry_route = String::from("/__BUNDLE_ID__/__TACHYON_COMPANION_CALL__");
        let source = swift_source(&application(), "tacNativeInvoke(payload)", &routed);
        assert!(source.contains(r#"var route = "/__BUNDLE_ID__/__TACHYON_COMPANION_CALL__""#));
    }

    #[test]
    fn the_host_is_a_full_screen_view_over_the_bundle() {
        let source = swift_source(&application(), "tacNativeInvoke(payload)", &index());
        assert!(source.contains("import UIKit"));
        assert!(!source.contains("import AppKit"));
        assert!(source.contains("controller.created"));
        assert!(source.contains("TachyonAssetSchemeHandler"));
        assert!(source.contains("tachyon-app://bundle/"));
        assert!(source.contains("WKScriptMessageHandlerWithReply"));
        assert!(source.contains("didStartProvisionalNavigation"));
        assert!(source.contains("tachyonDisposeCompanions()"));
        assert!(
            source.contains(
                r#"["init", "get", "set", "call", "event", "dispose"].contains(operation)"#
            )
        );
        assert!(!source.contains("UIViewRepresentable"));
    }

    #[test]
    fn plist_declares_a_launchable_simulator_bundle() {
        let plist = info_plist(
            &application(),
            &[String::from("AppIcon60x60@2x.png")],
            &IosDestination::SIMULATOR.plist_keys(""),
        );
        assert!(plist.contains("dev.tachyon.native-catalog"));
        assert!(plist.contains("<string>iPhoneSimulator</string>"));
        assert!(plist.contains("<key>UILaunchScreen</key>"));
        assert!(plist.contains("<key>MinimumOSVersion</key><string>17.4</string>"));
        assert!(plist.contains(
            "<key>CFBundleIcons</key><dict><key>CFBundlePrimaryIcon</key><dict><key>CFBundleIconFiles</key><array><string>AppIcon60x60@2x.png</string></array></dict></dict>"
        ));
        let plain = info_plist(
            &application(),
            &[],
            &IosDestination::SIMULATOR.plist_keys(""),
        );
        assert!(!plain.contains("CFBundleIcons"));
    }

    #[test]
    fn plist_adopts_the_scene_life_cycle_with_one_window_scene() {
        for keys in [
            IosDestination::SIMULATOR.plist_keys(""),
            IosDestination::DEVICE.plist_keys(""),
        ] {
            let plist = info_plist(&application(), &[], &keys);
            assert!(plist.contains("<key>UIApplicationSceneManifest</key><dict>"));
            assert!(plist.contains("<key>UIApplicationSupportsMultipleScenes</key><false/>"));
            assert!(plist.contains(
                "<key>UIWindowSceneSessionRoleApplication</key><array><dict><key>UISceneConfigurationName</key><string>Default Configuration</string><key>UISceneDelegateClassName</key><string>TachyonSceneDelegate</string></dict></array>"
            ));
        }
    }

    #[test]
    fn the_scene_delegate_owns_the_window_and_the_application_delegate_names_it() {
        let source = swift_source(&application(), "tacNativeInvoke(payload)", &index());
        assert!(source.contains("@objc(TachyonSceneDelegate)\nfinal class TachyonSceneDelegate: UIResponder, UIWindowSceneDelegate {"));
        assert!(source.contains("let window = UIWindow(windowScene: windowScene)"));
        assert!(source.contains("configuration.delegateClass = TachyonSceneDelegate.self"));
        assert!(source.contains(
            "UISceneConfiguration(name: \"Default Configuration\", sessionRole: session.role)"
        ));
        assert!(source.contains("UIScene.didEnterBackgroundNotification: \"background\""));
        assert!(!source.contains("UIScreen.main.bounds"));
        let delegate = source
            .split("private final class AppDelegate")
            .nth(1)
            .and_then(|rest| rest.split("final class TachyonSceneDelegate").next())
            .unwrap_or_default();
        assert!(!delegate.contains("UIWindow"), "{delegate}");
    }

    #[test]
    fn a_raised_floor_reaches_the_plist() {
        let mut raised = application();
        raised.minimum_system = raised
            .minimum_system
            .with_floor(NativeTarget::Ios, SystemVersion::new(18, 2));
        let plist = info_plist(&raised, &[], &IosDestination::SIMULATOR.plist_keys(""));
        assert!(plist.contains("<key>MinimumOSVersion</key><string>18.2</string>"));
    }

    #[test]
    fn plist_carries_the_version_and_the_build() {
        let mut application = application();
        application.version = String::from("2.1.0");
        application.build = 7;
        let plist = info_plist(&application, &[], &IosDestination::SIMULATOR.plist_keys(""));
        assert!(plist.contains("<key>CFBundleShortVersionString</key><string>2.1.0</string>"));
        assert!(plist.contains("<key>CFBundleVersion</key><string>7</string>"));
    }

    #[test]
    fn a_device_plist_runs_on_iphoneos() {
        let keys = IosDestination::DEVICE
            .plist_keys("\n<key>DTSDKName</key><string>iphoneos18.2</string>");
        let plist = info_plist(&application(), &[], &keys);
        assert!(plist.contains(
            "<key>CFBundleSupportedPlatforms</key><array><string>iPhoneOS</string></array>"
        ));
        assert!(plist.contains("<key>LSRequiresIPhoneOS</key><true/>"));
        assert!(plist.contains("<key>DTSDKName</key><string>iphoneos18.2</string>"));
        assert!(!plist.contains("iPhoneSimulator"));
        assert!(plist.contains("<key>MinimumOSVersion</key>"));
    }

    #[test]
    fn plist_carries_the_manifest_reason_for_location() {
        assert!(
            !info_plist(
                &application(),
                &[],
                &IosDestination::SIMULATOR.plist_keys("")
            )
            .contains("NSLocation")
        );
        let mut located = application();
        located.permissions = yckr_core::browser_api_permissions::BrowserApiPermissions::declared(
            &[String::from("geolocation"), String::from("notifications")],
            &std::collections::BTreeMap::from([
                (
                    String::from("geolocation"),
                    String::from("Shows stores & more"),
                ),
                (String::from("notifications"), String::from("Order updates")),
            ]),
        );
        let plist = info_plist(&located, &[], &IosDestination::SIMULATOR.plist_keys(""));
        assert!(plist.contains(
            "<key>NSLocationWhenInUseUsageDescription</key><string>Shows stores &amp; more</string>"
        ));
    }

    #[test]
    fn plist_carries_the_manifest_reason_for_the_local_network_with_peers() {
        let plain = info_plist(
            &application(),
            &[],
            &IosDestination::SIMULATOR.plist_keys(""),
        );
        assert!(!plain.contains("NSLocalNetworkUsageDescription"), "{plain}");
        let mut peers = application();
        peers.permissions = yckr_core::browser_api_permissions::BrowserApiPermissions::declared(
            &[String::from("peers")],
            &std::collections::BTreeMap::from([(
                String::from("peers"),
                String::from("Connects to your other devices"),
            )]),
        );
        let plist = info_plist(&peers, &[], &IosDestination::SIMULATOR.plist_keys(""));
        assert!(plist.contains(
            "<key>NSLocalNetworkUsageDescription</key><string>Connects to your other devices</string>"
        ));
    }

    #[test]
    fn a_linked_swift_service_reaches_the_window_controls_and_the_window_settings_are_built_in() {
        let linked = swift_source(&application(), "tacNativeInvoke(payload)", &index());
        assert!(linked.contains("NativeCapabilities.call = { capability, payload in"));
        assert!(linked.contains("private enum IosWindowSettings"));
        assert!(linked.contains("IosWindowSettings.prepare(self.view, view)"));
        assert!(linked.contains("override var prefersStatusBarHidden: Bool"));
        assert!(!linked.contains("__IOS_WINDOW_SETTINGS__"));
        assert!(!linked.contains("__NATIVE_CAPABILITY_REGISTER__"));
        assert!(!linked.contains("__tachyonTitleBar ??="));
        let alone = swift_source(&application(), "\"{}\"", &index());
        assert!(!alone.contains("NativeCapabilities.call ="));
        let mut integrated = application();
        integrated.window.title_bar = yckr_core::native_title_bar::NativeTitleBar::Integrated;
        let source = swift_source(&integrated, "tacNativeInvoke(payload)", &index());
        assert!(source.contains("globalThis.__tachyonTitleBar ??= new (class TacMobileTitleBar"));
        assert!(source.contains("case \"window.titleBarInsets\":"));
    }

    #[test]
    fn the_ios_host_opens_the_document_picker_for_the_page_linked_services_and_webassembly_services()
     {
        let mut granted = application();
        granted.native_capabilities = vec![String::from("filePicker")];
        let source = swift_source(&granted, "tacRustInvoke(payload)", &index());
        let start = source
            .split("func webView(_ webView: WKWebView, start task: WKURLSchemeTask) {")
            .nth(1)
            .unwrap_or_default();
        assert!(
            start.starts_with("\n        if IosCapabilityRoute.start(webView, task) { return }")
        );
        for check in [
            "import UniformTypeIdentifiers",
            "final class IosFilePicker: NSObject, UIDocumentPickerDelegate",
            "UIDocumentPickerViewController(forOpeningContentTypes: contentTypes, asCopy: false)",
            "IosCapabilityRoute.stop(task)",
            "IosFilePicker.shared.call(String(capability.dropFirst(11)), request) { replyHandler($0, nil) }",
            "return IosFilePicker.shared.callNow(String(capability.dropFirst(11)), request)",
            "IosFilePicker.shared.call(String(capability.dropFirst(11)), request, answered)",
            "IosFilePicker.shared.granted = true",
            "IosFilePicker.shared.presenter = self",
            "tachyonDisposeCompanions()\n        IosFilePicker.shared.disposeAll()",
            "globalThis.__tachyonNativeFilePickerRoute = true; globalThis.__tachyonNativeGrants = [\\\"filePicker\\\"];",
            "struct FilePickerResult: Codable",
        ] {
            assert!(source.contains(check), "{check}");
        }
        for placeholder in [
            "__NATIVE_FILE_PICKER__",
            "__NATIVE_CAPABILITY_ROUTE__",
            "__NATIVE_CAPABILITY_MODELS__",
            "__NATIVE_FILE_PICKER_GRANTED__",
            "__NATIVE_GRANTS__",
        ] {
            assert!(!source.contains(placeholder), "{placeholder}");
        }
        let linked = swift_source(&application(), "tacNativeInvoke(payload)", &index());
        assert!(linked.contains("IosFilePicker.shared.granted = false"));
        assert!(!linked.contains("struct FilePickerResult: Codable"));
    }

    #[test]
    fn the_plist_follows_the_manifest_orientation_and_background_color() {
        let mut turned = application();
        turned.window.orientation = yckr_core::native_orientation::NativeOrientation::Landscape;
        turned.window.background_color = Some(yckr_core::native_theme_color::NativeThemeColor {
            red: 1,
            green: 2,
            blue: 3,
        });
        let plist = info_plist(&turned, &[], &IosDestination::SIMULATOR.plist_keys(""));
        assert!(plist.contains("<string>UIInterfaceOrientationLandscapeLeft</string>"));
        assert!(!plist.contains("UIInterfaceOrientationPortrait"));
        assert!(plist.contains("<key>UIColorName</key><string>TachyonLaunchBackground</string>"));
        let default = info_plist(
            &application(),
            &[],
            &IosDestination::SIMULATOR.plist_keys(""),
        );
        assert!(default.contains("<string>UIInterfaceOrientationPortraitUpsideDown</string>"));
    }

    #[test]
    fn the_host_sends_the_application_state_when_the_app_enters_the_background_and_returns() {
        let source = swift_source(&application(), "tacNativeInvoke(payload)", &index());
        assert!(source.contains("UIApplication.didEnterBackgroundNotification: \"background\""));
        assert!(source.contains("UIApplication.willEnterForegroundNotification: \"foreground\""));
        assert!(source.contains("beginBackgroundTask"));
        assert!(source.contains("globalThis.__tachyonApplicationState?.('"));
        assert!(source.contains("AppleApplicationState.shared.post()"));
        assert!(!source.contains("__NATIVE_APPLICATION_STATE__"));
    }

    #[test]
    fn the_host_publishes_companion_signals_only_as_json() {
        let source = swift_source(&application(), "tacNativeInvoke(payload)", &index());
        assert!(source.contains(
            "JSONSerialization.data(withJSONObject: payload, options: [.fragmentsAllowed])"
        ));
        assert!(
            source.contains(
                "\"globalThis.__tachyonCompanionPublish(JSON.parse(\" + literal + \"))\""
            )
        );
        assert!(!source.contains("__tachyonCompanionPublish(\" + payload"));
    }

    #[test]
    fn bundle_assets_forbid_content_type_sniffing() {
        let source = swift_source(&application(), "tacNativeInvoke(payload)", &index());
        let response = source
            .split("\"Content-Type\": TachyonAssetSchemeHandler.mimeType(file.pathExtension),")
            .nth(1)
            .and_then(|rest| rest.split(']').next())
            .unwrap_or_default();
        assert!(
            response.contains("\"X-Content-Type-Options\": \"nosniff\","),
            "{response}"
        );
    }

    #[test]
    fn the_file_picker_route_answers_only_the_bundle_main_document() {
        let route = include_str!("capabilities/IosCapabilityRoute.swift");
        assert!(route.contains(
            "guard let url = task.request.url, url.host == \"bundle\", url.path.hasPrefix(path)"
        ));
        assert!(route.contains("$0.host == \"bundle\" }) ?? false,"));
        assert!(!route.contains("?? true"));
    }

    #[test]
    fn background_call_audio_adds_the_audio_mode_and_tells_the_page() {
        let mut calling = application();
        calling.media = serde_json::from_str(r#"{"background": true}"#).unwrap_or_default();
        let plist = info_plist(&calling, &[], &IosDestination::SIMULATOR.plist_keys(""));
        assert!(
            plist.contains("<key>UIBackgroundModes</key><array><string>audio</string></array>"),
            "{plist}"
        );
        let source = swift_source(&calling, "tacRustInvoke(payload)", &index());
        assert!(source.contains("globalThis.__tachyonMediaBackground = true;"));
        let quiet = application();
        let plain = info_plist(&quiet, &[], &IosDestination::SIMULATOR.plist_keys(""));
        assert!(!plain.contains("UIBackgroundModes"), "{plain}");
        let source = swift_source(&quiet, "tacRustInvoke(payload)", &index());
        assert!(!source.contains("__tachyonMediaBackground"));
        assert!(!source.contains("__MEDIA_BACKGROUND__"));
    }
}

use yckr_core::native_tool_failure::native_tool_failure;
