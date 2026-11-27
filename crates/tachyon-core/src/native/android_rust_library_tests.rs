use super::android::{AndroidHostGenerator, java_source, linked_java_source};
use super::android_architecture::AndroidArchitecture;
use super::android_rust_libraries::AndroidRustLibraries;
use std::path::Path;
use yckr_core::native_config::NativeApplication;

struct AndroidRustLibraryCheck;

impl AndroidRustLibraryCheck {
    const PACKAGE: &'static str = "dev.tachyon.rust_probe";
    const JAVA_DECLARATIONS: [&'static str; 9] = [
        "package dev.tachyon.host;",
        "private static native void install(byte[] storeFolder);",
        "private static native byte[] call(byte[] request);",
        "private static native boolean start();",
        "private static native void stop();",
        "private static void publish(byte[] payload)",
        "private static void dispatch()",
        "private static byte[] capability(byte[] capability, byte[] payload)",
        "private static byte[] http(byte[] method, byte[] url, byte[] headers, byte[] body, long timeoutMs, long limit)",
    ];
    const RUST_BINDINGS: [&'static str; 8] = [
        "Java_dev_tachyon_host_TachyonRust_install",
        "Java_dev_tachyon_host_TachyonRust_call",
        "Java_dev_tachyon_host_TachyonRust_start",
        "Java_dev_tachyon_host_TachyonRust_stop",
        "c\"publish\", c\"([B)V\"",
        "c\"dispatch\", c\"()V\"",
        "c\"capability\", c\"([B[B)[B\"",
        "c\"http\", c\"([B[B[B[BJJ)[B\"",
    ];

    fn application() -> NativeApplication {
        NativeApplication {
            name: String::from("Rust Probe"),
            executable_name: String::from("RustProbe"),
            application_id: String::from("dev.tachyon.rust-probe"),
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

    fn source(has_kotlin: bool, rust_services: &[String]) -> String {
        linked_java_source(
            &Self::application(),
            Self::PACKAGE,
            (has_kotlin, rust_services),
            &Self::index(),
        )
    }
}

#[test]
fn rust_services_reach_the_linked_library_and_kotlin_keeps_the_other_services() {
    let source = AndroidRustLibraryCheck::source(true, &[String::from("rustCounter")]);
    assert!(source.contains("return rustOrCompanion(request);"));
    assert!(
        source
            .contains("return rust != null ? rust : TachyonCompanionKt.tacNativeInvoke(request);")
    );
    assert!(source.contains("java.util.Arrays.asList(\"rustCounter\")"));
    assert!(source.contains("TacBridge.setEmit(this::relayPublish);"));
    assert!(source.contains("installRustCompanion();"));
    assert!(source.contains("\"host-resume\".equals(operation)"));
    for placeholder in [
        "__RUST_SERVICES__",
        "__OTHER_COMPANION_CALL__",
        "__NATIVE_RUST_SERVICES__",
    ] {
        assert!(
            !source.contains(placeholder),
            "{placeholder} is left in the host"
        );
    }
}

#[test]
fn rust_without_kotlin_answers_other_services_with_the_empty_companion() {
    let source = AndroidRustLibraryCheck::source(false, &[String::from("rustCounter")]);
    assert!(source.contains("return rust != null ? rust : emptyCompanion(request);"));
    assert!(!source.contains("TachyonCompanionKt"));
    assert!(
        source
            .lines()
            .any(|line| line.trim() == "installRustCompanion();"),
        "the Rust library is installed outside the no-companion comment"
    );
}

#[test]
fn a_host_without_rust_services_names_no_rust_symbol() {
    let source = java_source(
        &AndroidRustLibraryCheck::application(),
        AndroidRustLibraryCheck::PACKAGE,
        true,
        &AndroidRustLibraryCheck::index(),
    );
    assert!(!source.contains("TachyonRust"));
    assert!(!source.contains("rustOrCompanion"));
    assert!(!source.contains("__NATIVE_RUST_SERVICES__"));
}

#[test]
fn the_java_library_and_the_rust_bridge_agree_on_every_jni_name() {
    let java = AndroidHostGenerator::RUST_LIBRARY_SOURCE;
    for declaration in AndroidRustLibraryCheck::JAVA_DECLARATIONS {
        assert!(
            java.contains(declaration),
            "TachyonRust.java has no {declaration}"
        );
    }
    assert!(java.contains("System.loadLibrary(\"__LIBRARY__\");"));
    let rust = super::rust::companion_prelude();
    for binding in AndroidRustLibraryCheck::RUST_BINDINGS {
        assert!(rust.contains(binding), "the Rust prelude has no {binding}");
    }
}

#[test]
fn every_abi_library_goes_where_gradle_packages_it() {
    let project = Path::new("project");
    let placed: Vec<_> = AndroidArchitecture::UNIVERSAL
        .abis()
        .iter()
        .map(|(abi, _)| AndroidRustLibraries::library_path(project, abi))
        .collect();
    assert_eq!(
        placed,
        [
            Path::new("project/app/src/main/jniLibs/arm64-v8a/libtachyoncompanion.so"),
            Path::new("project/app/src/main/jniLibs/x86_64/libtachyoncompanion.so"),
        ]
    );
    let triples: Vec<&str> = AndroidArchitecture::UNIVERSAL
        .abis()
        .iter()
        .map(|(_, triple)| *triple)
        .collect();
    assert_eq!(triples, ["aarch64-linux-android", "x86_64-linux-android"]);
}
