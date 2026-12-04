use super::compiler::NativeBuildOptions;
use super::host::{
    GeneratedHost, c_string_escape, first_line, run_tool, stage_application, write,
    write_host_source,
};
use super::linux_packages::LinuxPackages;
use super::native_reproducibility::NativeReproducibility;
use crate::Failure;
use crate::KyckrCode;
use std::path::{Path, PathBuf};
use yckr_core::native_config::NativeApplication;
use yckr_core::native_route_index::NativeRouteIndex;
use yckr_core::xml_escape::xml_escape;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct LinuxHostGenerator;

impl LinuxHostGenerator {
    const PKG_CONFIG_MODULES: [&str; 5] = [
        "gtk4",
        "webkitgtk-6.0",
        "javascriptcoregtk-6.0",
        "gmodule-2.0",
        "gio-unix-2.0",
    ];
    const DESKTOP: super::desktop_host_source::DesktopHostSource =
        super::desktop_host_source::DesktopHostSource {
            menus: include_str!("linux_menus.c"),
            tray: include_str!("linux_tray.c"),
            quit: "Quit",
            mnemonic: '_',
            target: yckr_contracts::NativeTarget::Linux,
        };

    pub(super) async fn generate(
        application: &NativeApplication,
        index: &NativeRouteIndex,
        companions: &[super::registry::NativeCompanionInput],
        web_bundle: &Path,
        stage: &Path,
        options: &NativeBuildOptions,
    ) -> Result<GeneratedHost, Failure> {
        let bundle = stage.join(&application.executable_name);
        let resources = bundle.join("resources");
        stage_application(index, web_bundle, stage, &resources)?;

        let rust_companion = super::rust::RustCompanion::stage_for_host(
            companions,
            stage,
            application,
            crate::native::rust::linkage::Linkage::Shared,
        )?;
        let source_path = stage.join("project").join("tachyon_host.c");
        let pages = super::development_pages::DevelopmentPages::serving(
            options.development_origin.as_ref(),
        );
        write_host_source(&source_path, &c_source_serving(application, index, pages))?;
        write(
            &bundle.join(format!("{}.desktop", application.application_id)),
            desktop_entry(application).as_bytes(),
        )?;
        stage_icon(application, web_bundle, &bundle)?;
        if !options.package {
            return Ok(GeneratedHost::not_packaged(PathBuf::from(
                "project/tachyon_host.c",
            )));
        }

        let executable = bundle.join("bin").join(&application.executable_name);
        let modules =
            super::linux_crypto::LinuxCrypto::pkg_config_modules(&application.permissions);
        let compiler_version = compile_c(&source_path, &executable, modules).await?;
        compile_rust_companion(application, rust_companion.as_deref(), &bundle).await?;
        let application_bundle =
            LinuxPackages::published(application, options.release, web_bundle, stage).await?;
        Ok(GeneratedHost {
            application_bundle,
            toolchain_name: String::from("cc"),
            toolchain_version: compiler_version,
        })
    }
}

async fn compile_rust_companion(
    application: &NativeApplication,
    rust_companion: Option<&Path>,
    bundle: &Path,
) -> Result<(), Failure> {
    let Some(source) = rust_companion else {
        return Ok(());
    };
    let bin = bundle.join("bin");
    super::rust::RustCompanion::compile_companion(
        application,
        source,
        crate::native::rust::linkage::Linkage::Shared,
        None,
        &bin.join("libtachyoncompanion.so"),
        &bin,
    )
    .await?;
    Ok(())
}

pub(super) async fn compile_c(
    source: &Path,
    executable: &Path,
    modules: &[&str],
) -> Result<String, Failure> {
    if !cfg!(target_os = "linux") {
        return Err(native_tool_failure(
            KyckrCode::of(1605),
            "The Linux host requires a Linux build machine with GTK4 and WebKitGTK.",
        ));
    }
    if let Some(parent) = executable.parent() {
        super::host::native_io(std::fs::create_dir_all(parent), parent)?;
    }
    let version = first_line(&run_tool("cc", &["--version"]).await?, "cc unknown");
    let mut flags = Vec::new();
    for stage in ["--cflags", "--libs"] {
        let mut arguments = vec![stage];
        arguments.extend_from_slice(&LinuxHostGenerator::PKG_CONFIG_MODULES);
        arguments.extend_from_slice(modules);
        let output = run_tool("pkg-config", &arguments).await?;
        flags.extend(output.split_whitespace().map(String::from));
    }
    let path_maps = NativeReproducibility::c_path_maps([source]);
    let source = source.to_str().ok_or_else(|| {
        native_tool_failure(
            KyckrCode::of(1605),
            "Host source path is not valid Unicode.",
        )
    })?;
    let executable = executable.to_str().ok_or_else(|| {
        native_tool_failure(
            KyckrCode::of(1605),
            "Application path is not valid Unicode.",
        )
    })?;
    let mut arguments = vec!["-std=gnu17", "-O2", "-Wall", "-Wextra", "-Werror", source];
    arguments.extend(path_maps.iter().map(String::as_str));
    arguments.extend(flags.iter().map(String::as_str));
    arguments.extend_from_slice(&["-o", executable]);
    NativeReproducibility::run_tool("cc", &arguments).await?;
    Ok(version)
}

fn gtk_application_id(application_id: &str) -> String {
    application_id.replace('-', "_")
}

fn desktop_entry(application: &NativeApplication) -> String {
    let icon_name = gtk_application_id(&application.application_id);
    let icon = application
        .largest_icon()
        .map_or_else(String::new, |_| format!("Icon={icon_name}\n"));
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={name}\n\
         Exec=bin/{executable}{exec_argument}\n\
         {icon}{mime_types}\
         Terminal=false\n\
         Categories=Utility;\n\
         X-Tachyon-Version={version}\n\
         X-Tachyon-Build={build}\n",
        name = xml_escape(&application.name),
        executable = application.executable_name,
        exec_argument = application.links.desktop_exec_argument(),
        mime_types = application.links.desktop_mime_types(),
        version = application.version,
        build = application.build,
    )
}

fn stage_icon(
    application: &NativeApplication,
    web_bundle: &Path,
    bundle: &Path,
) -> Result<(), Failure> {
    let Some(source) = application.largest_icon() else {
        return Ok(());
    };
    let origin = web_bundle.join(source.trim_start_matches('/'));
    if !origin.is_file() {
        return Ok(());
    }
    let icon_name = gtk_application_id(&application.application_id);
    let destination = bundle
        .join("share/icons/hicolor/256x256/apps")
        .join(format!("{icon_name}.png"));
    if let Some(parent) = destination.parent() {
        super::host::native_io(std::fs::create_dir_all(parent), parent)?;
    }
    super::host::native_io(
        std::fs::copy(&origin, &destination).map(|_| ()),
        &destination,
    )
}

#[cfg(test)]
pub(super) fn c_source(application: &NativeApplication, index: &NativeRouteIndex) -> String {
    c_source_serving(
        application,
        index,
        super::development_pages::DevelopmentPages::none(),
    )
}

pub(super) fn c_source_serving(
    application: &NativeApplication,
    index: &NativeRouteIndex,
    pages: super::development_pages::DevelopmentPages<'_>,
) -> String {
    let local_bundle = super::routes::c_local_bundle(index, &[], "tachyon://app");
    let gtk_app_id = c_string_escape(&gtk_application_id(&application.application_id));
    let template = LinuxHostGenerator::C_HOST
        .replace(
            "__NATIVE_FILE_PICKER__",
            &super::linux_file_picker::LinuxFilePicker::source(&application.native_capabilities),
        )
        .replace(
            "__NATIVE_WINDOW_CONTROLS__",
            &super::linux_window_controls::LinuxWindowControls::source(&application.window),
        )
        .replace(
            "__NATIVE_WINDOW_APPEARANCE__",
            &super::linux_window_appearance::LinuxWindowAppearance::source(&application.window),
        )
        .replace(
            "__WEB_ENGINE_CHECK__",
            &super::linux_web_engine_check::LinuxWebEngineCheck::source(application),
        )
        .replace(
            "__NATIVE_BROWSER_APIS__",
            &super::linux_browser_apis::LinuxBrowserApis::source(&application.permissions),
        )
        .replace(
            "__NATIVE_CRYPTO__",
            super::linux_crypto::LinuxCrypto::source(&application.permissions),
        )
        .replace(
            "__NATIVE_RECORDER__",
            super::linux_recorder_files::LinuxRecorderFiles::SOURCE,
        )
        .replace(
            "__NATIVE_TITLE_BAR__",
            &super::linux_title_bar::LinuxTitleBar::source(&application.window),
        )
        .replace(
            "__APPLICATION_STATE__",
            LinuxHostGenerator::APPLICATION_STATE,
        )
        .replace("__NATIVE_SYSTEM_BACK__", LinuxHostGenerator::SYSTEM_BACK)
        .replace("__NATIVE_TASKS__", LinuxHostGenerator::TASK_HTTP)
        .replace(
            "__NATIVE_CAPABILITY_ROUTE__",
            LinuxHostGenerator::CAPABILITY_ROUTE,
        )
        .replace("__DEVELOPMENT_PAGES__", &pages.linux());
    LinuxHostGenerator::DESKTOP.render(
        &template,
        application,
        index,
        &[
            ("__LOCAL_BUNDLE_HELPERS__", &local_bundle),
            ("__GTK_APP_ID__", &gtk_app_id),
        ],
    )
}

#[cfg(test)]
pub(super) const fn host_source() -> &'static str {
    LinuxHostGenerator::C_HOST
}

impl LinuxHostGenerator {
    const APPLICATION_STATE: &str = include_str!("linux_application_state.c");
    const TASK_HTTP: &str = include_str!("linux_task_http.c");
    const SYSTEM_BACK: &str = include_str!("linux_system_back.c");
    const CAPABILITY_ROUTE: &str = include_str!("linux_capability_route.c");
    const C_HOST: &str = r#"#include <gtk/gtk.h>
#include <gio/gio.h>
#include <gmodule.h>
#include <libsoup/soup.h>
#include <jsc/jsc.h>
#include <webkit/webkit.h>

#include <limits.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include <fcntl.h>
#include <sys/stat.h>
#include <gio/gunixinputstream.h>
#include <glib-unix.h>
#include <signal.h>
#include <stdbool.h>

__LOCAL_BUNDLE_HELPERS__

__EXTERNAL_LINK_HELPER__

#define TACHYON_APP_NAME "__APP_NAME__"
#define TACHYON_BUNDLE_ID "__BUNDLE_ID__"
#define TACHYON_ENTRY_ROUTE "__ENTRY_ROUTE__"
#define TACHYON_STORAGE_SETTLE_MS 750

__DEEP_LINK_HELPER__

static const gchar *TACHYON_NATIVE_SHIM = "__NATIVE_SHIM__";

static gchar *g_route = NULL;
static gchar *g_launch_target = NULL;
static WebKitWebView *g_view = NULL;
static int g_bundle_fd = -1;
static gint g_pending_publishes = 0;
static gboolean g_application_failed = FALSE;
static gboolean g_application_stopped = FALSE;
static void tachyon_record(const gchar *event);

typedef bool (*TachyonApplicationStart)(void);
typedef void (*TachyonApplicationShutdown)(void);

static TachyonApplicationStart g_application_start = NULL;
static TachyonApplicationShutdown g_application_shutdown = NULL;
static void tachyon_window_content_size(GtkWindow *window, int width, int height);
static const char *tachyon_title_bar_title(const char *requested);

__WEB_ENGINE_CHECK__

__NATIVE_FILE_PICKER__

__NATIVE_WINDOW_CONTROLS__

__NATIVE_WINDOW_APPEARANCE__

static gboolean tachyon_trusted_view(WebKitWebView *view) {
  char path[TACHYON_PATH_LIMIT];
  return view != NULL && tachyon_local_path(webkit_web_view_get_uri(view), path, sizeof(path)) &&
         tachyon_document_route(path) != NULL;
}

__NATIVE_SYSTEM_BACK__

__NATIVE_BROWSER_APIS__

__NATIVE_CRYPTO__

__NATIVE_RECORDER__

__NATIVE_TITLE_BAR__

static int tachyon_open_resource(const char *relative) {
  if (g_bundle_fd < 0 || relative[0] == '\0') return -1;
  int current = dup(g_bundle_fd);
  gchar **parts = g_strsplit(relative, "/", -1);
  for (gsize index = 0; parts[index] != NULL && current >= 0; index++) {
    if (parts[index][0] == '\0' || strcmp(parts[index], ".") == 0 || strcmp(parts[index], "..") == 0) { close(current); current = -1; break; }
    int flags = O_RDONLY | O_CLOEXEC | O_NOFOLLOW;
    if (parts[index + 1] != NULL) flags |= O_DIRECTORY;
    int next = openat(current, parts[index], flags);
    close(current);
    current = next;
  }
  g_strfreev(parts);
  return current;
}

static const char *tachyon_content_type(const char *path) {
  const char *extension = strrchr(path, '.');
  if (extension == NULL) return "application/octet-stream";
  if (strcmp(extension, ".html") == 0) return "text/html; charset=utf-8";
  if (strcmp(extension, ".js") == 0 || strcmp(extension, ".mjs") == 0) return "text/javascript; charset=utf-8";
  if (strcmp(extension, ".css") == 0) return "text/css; charset=utf-8";
  if (strcmp(extension, ".json") == 0) return "application/json";
  if (strcmp(extension, ".wasm") == 0) return "application/wasm";
  if (strcmp(extension, ".svg") == 0) return "image/svg+xml";
  if (strcmp(extension, ".png") == 0) return "image/png";
  if (strcmp(extension, ".jpg") == 0 || strcmp(extension, ".jpeg") == 0) return "image/jpeg";
  if (strcmp(extension, ".woff2") == 0) return "font/woff2";
  return "application/octet-stream";
}

__NATIVE_CAPABILITY_ROUTE__

__DEVELOPMENT_PAGES__

static void tachyon_scheme_request(WebKitURISchemeRequest *request, gpointer data) {
  (void)data;
  if (tachyon_capability_route(request)) return;
  char path[TACHYON_PATH_LIMIT], relative[TACHYON_PATH_LIMIT];
  int descriptor = -1;
  if (tachyon_local_path(webkit_uri_scheme_request_get_uri(request), path, sizeof(path))) {
    descriptor = tachyon_open_resource(path + 1);
    if (descriptor >= 0) { struct stat info; if (fstat(descriptor, &info) != 0 || !S_ISREG(info.st_mode)) { close(descriptor); descriptor = -1; } }
    if (descriptor >= 0) g_strlcpy(relative, path + 1, sizeof(relative));
    else if (tachyon_bundle_path(path, relative, sizeof(relative))) descriptor = tachyon_open_resource(relative);
    if (tachyon_development_request(request, descriptor >= 0 ? relative : path + 1)) {
      if (descriptor >= 0) close(descriptor);
      return;
    }
  }
  struct stat info;
  if (descriptor < 0 || fstat(descriptor, &info) != 0 || !S_ISREG(info.st_mode) || info.st_size < 0 || info.st_size > 16 * 1024 * 1024) {
    if (descriptor >= 0) close(descriptor);
    GError *error = g_error_new_literal(G_IO_ERROR, G_IO_ERROR_NOT_FOUND, "Local application resource is unavailable.");
    webkit_uri_scheme_request_finish_error(request, error); g_error_free(error); return;
  }
  GInputStream *stream = g_unix_input_stream_new(descriptor, TRUE);
  WebKitURISchemeResponse *response = webkit_uri_scheme_response_new(stream, info.st_size);
  webkit_uri_scheme_response_set_content_type(response, tachyon_content_type(relative));
  SoupMessageHeaders *headers = soup_message_headers_new(SOUP_MESSAGE_HEADERS_RESPONSE);
  soup_message_headers_append(headers, "Content-Type", tachyon_content_type(relative));
  soup_message_headers_append(headers, "Content-Security-Policy", "__CONTENT_SECURITY_POLICY__");
  soup_message_headers_append(headers, "X-Content-Type-Options", "nosniff");
  webkit_uri_scheme_response_set_http_headers(response, headers);
  webkit_uri_scheme_request_finish_with_response(request, response);
  g_object_unref(response); g_object_unref(stream);
}

typedef void (*TachyonExternalLaunch)(const char *);

static void tachyon_external_launched(GObject *source, GAsyncResult *result, gpointer data) {
  (void)data;
  GError *error = NULL;
  if (!gtk_uri_launcher_launch_finish(GTK_URI_LAUNCHER(source), result, &error)) tachyon_record("link.external.failed");
  g_clear_error(&error);
  g_object_unref(source);
}

static void tachyon_launch_external(const char *uri) {
  GtkUriLauncher *launcher = gtk_uri_launcher_new(uri);
  gtk_uri_launcher_launch(launcher, g_native_window, NULL, tachyon_external_launched, NULL);
}

static TachyonExternalLaunch g_external_launch = tachyon_launch_external;

static void tachyon_open_external(WebKitNavigationAction *action) {
  const char *uri = webkit_uri_request_get_uri(webkit_navigation_action_get_request(action));
  if (tachyon_external_link(uri)) g_external_launch(uri);
}

static GtkWidget *tachyon_create_view(WebKitWebView *view, WebKitNavigationAction *action, gpointer data) {
  (void)view;
  (void)data;
  tachyon_open_external(action);
  return NULL;
}

static gboolean tachyon_decide_policy(WebKitWebView *view, WebKitPolicyDecision *decision, WebKitPolicyDecisionType type, gpointer data) {
  (void)data;
  if (type != WEBKIT_POLICY_DECISION_TYPE_NAVIGATION_ACTION && type != WEBKIT_POLICY_DECISION_TYPE_NEW_WINDOW_ACTION) return FALSE;
  WebKitNavigationAction *action = webkit_navigation_policy_decision_get_navigation_action(WEBKIT_NAVIGATION_POLICY_DECISION(decision));
  if (type == WEBKIT_POLICY_DECISION_TYPE_NEW_WINDOW_ACTION) {
    tachyon_open_external(action); webkit_policy_decision_ignore(decision); return TRUE;
  }
  const char *uri = webkit_uri_request_get_uri(webkit_navigation_action_get_request(action));
  char path[TACHYON_PATH_LIMIT];
  if (!tachyon_local_path(uri, path, sizeof(path)) || tachyon_document_route(path) == NULL) {
    tachyon_open_external(action); webkit_policy_decision_ignore(decision); return TRUE;
  }
  const TachyonLocalRoute *route = tachyon_document_route(path);
  g_free(g_route); g_route = g_strdup(route->route);
  if (path[strlen(path) - 1] != '/' && strcmp(path + 1, route->document) != 0) {
    size_t boundary = strcspn(uri, "?#");
    if (boundary > TACHYON_PATH_LIMIT) { webkit_policy_decision_ignore(decision); return TRUE; }
    gchar *normalized = g_strdup_printf("%.*s/%s", (int)boundary, uri, uri + boundary);
    webkit_policy_decision_ignore(decision);
    webkit_web_view_load_uri(view, normalized); g_free(normalized); return TRUE;
  }
  return FALSE;
}

static gboolean tachyon_menu_window_open(void) {
  return g_native_window != NULL && g_view != NULL;
}

static gboolean tachyon_menu_page_shown(void) {
  return tachyon_trusted_view(g_view);
}

static void tachyon_menu_open_route(const char *route) {
  if (g_view == NULL) return;
  gchar *uri = g_strdup_printf("tachyon://app%s%s", route, g_str_has_suffix(route, "/") ? "" : "/");
  webkit_web_view_load_uri(g_view, uri);
  g_free(uri);
}

static gboolean tachyon_menu_edit(const char *command) {
  if (g_view == NULL) return FALSE;
  webkit_web_view_execute_editing_command(g_view, command);
  return TRUE;
}

__NATIVE_MENUS__

static gchar *tachyon_resource_root(void) {
  char buffer[PATH_MAX];
  ssize_t length = readlink("/proc/self/exe", buffer, sizeof(buffer) - 1);
  if (length <= 0) {
    return g_strdup("resources");
  }
  buffer[length] = '\0';
  gchar *bin_directory = g_path_get_dirname(buffer);
  gchar *bundle = g_path_get_dirname(bin_directory);
  gchar *resources = g_build_filename(bundle, "resources", NULL);
  g_free(bundle);
  g_free(bin_directory);
  return resources;
}

typedef const gchar *(*TachyonCompanionInvoke)(const gchar *);
typedef void (*TachyonCompanionFree)(const gchar *);
typedef void (*TachyonCompanionEmit)(const gchar *);
typedef void (*TachyonCompanionSetEmit)(TachyonCompanionEmit);

static TachyonCompanionInvoke g_companion_invoke = NULL;
static TachyonCompanionFree g_companion_free = NULL;

static gboolean tachyon_deliver_publish(gpointer payload) {
  gchar *text = payload;
  if (tachyon_trusted_view(g_view)) {
    JSCContext *context = jsc_context_new();
    JSCValue *value = jsc_value_new_from_json(context, text);
    if (value != NULL) {
      gchar *json = jsc_value_to_json(value, 0);
      gchar *script = g_strdup_printf("globalThis.__tachyonCompanionPublish(%s)", json);
      webkit_web_view_evaluate_javascript(g_view, script, -1, NULL, NULL, NULL, NULL, NULL);
      g_free(script); g_free(json); g_object_unref(value);
    }
    g_object_unref(context);
  }
  g_free(text);
  g_atomic_int_add(&g_pending_publishes, -1);
  return G_SOURCE_REMOVE;
}

static void tachyon_companion_emit(const gchar *payload) {
  if (payload == NULL || strnlen(payload, TACHYON_MESSAGE_LIMIT + 1) > TACHYON_MESSAGE_LIMIT) return;
  if (g_atomic_int_add(&g_pending_publishes, 1) >= 128) { g_atomic_int_add(&g_pending_publishes, -1); return; }
  g_idle_add(tachyon_deliver_publish, g_strdup(payload));
}

__NATIVE_TASKS__

static void tachyon_companion_load(void) {
  gchar *root = tachyon_resource_root();
  gchar *bundle = g_path_get_dirname(root);
  gchar *path = g_build_filename(bundle, "bin", "libtachyoncompanion.so", NULL);
  GModule *module = g_module_open(path, G_MODULE_BIND_LAZY);
  if (module != NULL) {
    g_module_symbol(module, "tac_native_invoke", (gpointer *)&g_companion_invoke);
    g_module_symbol(module, "tac_native_free", (gpointer *)&g_companion_free);
    TachyonCapabilitySetAdapter set_adapter = NULL;
    g_module_symbol(module, "tac_native_set_capability_adapter", (gpointer *)&set_adapter);
    if (set_adapter != NULL) set_adapter(tachyon_capability_call, tachyon_capability_free);
    TachyonCompanionSetEmit set_emit = NULL;
    g_module_symbol(module, "tac_native_set_emit", (gpointer *)&set_emit);
    if (set_emit != NULL) {
      set_emit(tachyon_companion_emit);
    }
    g_module_symbol(module, "tac_native_application_start", (gpointer *)&g_application_start);
    g_module_symbol(module, "tac_native_application_shutdown", (gpointer *)&g_application_shutdown);
    tachyon_menus_bind(module);
    tachyon_tasks_bind(module);
    if (g_companion_invoke != NULL && g_companion_free != NULL) {
      tachyon_record("companion.loaded");
    }
  }
  g_free(path);
  g_free(bundle);
  g_free(root);
}

static gchar *tachyon_companion_invoke(const gchar *request) {
  if (g_companion_invoke == NULL) {
    if (request != NULL && tachyon_payload_string_matches(request, "op", "init")) return g_strdup("{\"value\":{\"fields\":[],\"methods\":[]}}");
    return g_strdup("{\"error\":\"This application has no native companion.\"}");
  }
  const gchar *answer = g_companion_invoke(request != NULL ? request : "{}");
  gchar *copy = g_strdup(answer == NULL ? TACHYON_EMPTY_REPLY
      : strnlen(answer, TACHYON_MESSAGE_LIMIT + 1) <= TACHYON_MESSAGE_LIMIT ? answer : TACHYON_REPLY_TOO_LARGE);
  if (g_companion_free != NULL && answer != NULL) {
    g_companion_free(answer);
  }
  return copy;
}

static void tachyon_companion_dispose(void) {
  gchar *answer = tachyon_companion_invoke("{\"op\":\"host-dispose\"}");
  g_free(answer);
  tachyon_menus_refresh();
}

static void tachyon_application_stop(void) {
  if (g_application_stopped) return;
  g_application_stopped = TRUE;
  if (g_application_shutdown != NULL) g_application_shutdown();
}

static void tachyon_record(const gchar *event) {
  const gchar *state = g_get_user_state_dir();
  gchar *directory = g_build_filename(state, "tachyon", NULL);
  g_mkdir_with_parents(directory, 0700);
  gchar *path = g_build_filename(directory, TACHYON_BUNDLE_ID ".jsonl", NULL);
  gchar *entry = g_strdup_printf("{\"event\":\"%s\",\"route\":\"%s\"}\n", event,
                                 g_route != NULL ? g_route : TACHYON_ENTRY_ROUTE);
  FILE *handle = fopen(path, "a");
  if (handle != NULL) {
    fputs(entry, handle);
    fclose(handle);
  }
  g_free(entry);
  g_free(path);
  g_free(directory);
}

static gchar *tachyon_safe_name(const gchar *value) {
  GString *allowed = g_string_new(NULL);
  for (gsize index = 0; value[index] != '\0' && index < 64; index += 1) {
    gchar character = value[index];
    if (g_ascii_isalnum(character) || character == '.' || character == '_' ||
        character == '-') {
      g_string_append_c(allowed, character);
    }
  }
  if (allowed->len == 0) {
    g_string_append(allowed, "unnamed");
  }
  return g_string_free(allowed, FALSE);
}

static gboolean tachyon_on_host_call(WebKitUserContentManager *manager, JSCValue *value,
                                     WebKitScriptMessageReply *reply, gpointer data) {
  (void)manager;
  WebKitWebView *view = WEBKIT_WEB_VIEW(data);
  char path[TACHYON_PATH_LIMIT];
  if (!tachyon_trusted_view(view) || !tachyon_local_path(webkit_web_view_get_uri(view), path, sizeof(path))) {
    webkit_script_message_reply_return_error_message(reply, "Native calls require the local application document."); return TRUE;
  }
  gchar *capability = NULL;
  gchar *payload = NULL;
  if (jsc_value_is_object(value)) {
    JSCValue *name = jsc_value_object_get_property(value, "capability");
    JSCValue *body = jsc_value_object_get_property(value, "payload");
    if (jsc_value_is_string(name)) capability = jsc_value_to_string(name);
    if (jsc_value_is_string(body)) payload = jsc_value_to_string(body);
    g_object_unref(name);
    g_object_unref(body);
  }
  if (capability == NULL || payload == NULL || strlen(capability) > 64 || strlen(payload) > TACHYON_MESSAGE_LIMIT) {
    g_free(capability); g_free(payload);
    webkit_script_message_reply_return_error_message(reply, "Native message exceeds its bounds."); return TRUE;
  }

  if (g_str_has_prefix(capability, "browserApi.crypto.")) {
    tachyon_crypto_start(capability, payload, value, reply);
    g_free(capability);
    g_free(payload);
    return TRUE;
  }
  if (g_str_has_prefix(capability, "browserApi.recorder.")) {
    tachyon_recorder_start(capability, payload, value, reply);
    g_free(capability);
    g_free(payload);
    return TRUE;
  }

  gchar *answer = NULL;
  if (g_strcmp0(capability, "companion.invoke") == 0) {
    gboolean operation = tachyon_payload_string_matches(payload, "op", "init")
      || tachyon_payload_string_matches(payload, "op", "get")
      || tachyon_payload_string_matches(payload, "op", "set")
      || tachyon_payload_string_matches(payload, "op", "call")
      || tachyon_payload_string_matches(payload, "op", "event")
      || tachyon_payload_string_matches(payload, "op", "dispose");
    const TachyonLocalRoute *route = tachyon_document_route(path);
    answer = operation && route != NULL && tachyon_payload_route_matches(payload, route->route)
      ? tachyon_companion_invoke(payload) : g_strdup("{\"error\":\"Native route mismatch.\"}");
    tachyon_menus_refresh();
  } else if (g_strcmp0(capability, "window.dragRegions") == 0) {
    answer = tachyon_title_bar_regions(payload);
  } else if (g_str_has_prefix(capability, "window.") || g_str_has_prefix(capability, "filePicker.")) {
    answer = tachyon_capability_page_call(capability, payload);
  } else if (g_strcmp0(capability, "browserApi.share.open") == 0) {
    answer = tachyon_share_open(payload);
  } else if (g_strcmp0(capability, "browserApi.notifications.requestPermission") == 0) {
    answer = tachyon_notification_permission();
  } else if (g_strcmp0(capability, "browserApi.notifications.show") == 0) {
    answer = tachyon_notification_show(payload);
  } else if (g_strcmp0(capability, "browserApi.storageSpace.estimate") == 0) {
    answer = tachyon_storage_estimate();
  } else if (g_strcmp0(capability, "browserApi.storageSpace.persist") == 0) {
    answer = tachyon_storage_persist();
  } else {
    gchar *safe = tachyon_safe_name(capability);
    answer = g_strdup_printf(
        "{\"ok\":false,\"error\":\"linux host answers companion.invoke, window controls, the file picker and bridged browser APIs, not '%s'\"}", safe);
    g_free(safe);
  }

  JSCValue *result = jsc_value_new_string(jsc_value_get_context(value), answer);
  webkit_script_message_reply_return_value(reply, result);
  g_object_unref(result);
  g_free(answer);
  g_free(capability);
  g_free(payload);
  return TRUE;
}

__APPLICATION_STATE__

static void tachyon_on_load(WebKitWebView *view, WebKitLoadEvent event, gpointer data) {
  (void)view;
  (void)data;
  if (event == WEBKIT_LOAD_STARTED) {
    tachyon_file_picker_dispose_all();
    tachyon_recorder_dispose_all();
    tachyon_companion_dispose();
  }
  if (event == WEBKIT_LOAD_FINISHED) {
    tachyon_record("controller.mounted");
    tachyon_record("controller.active");
    tachyon_menus_refresh();
    tachyon_application_state_post();
  }
}

static WebKitNetworkSession *tachyon_network_session(void) {
  gchar *data = g_build_filename(g_get_user_data_dir(), TACHYON_BUNDLE_ID, "webkit", NULL);
  gchar *cache = g_build_filename(g_get_user_cache_dir(), TACHYON_BUNDLE_ID, "webkit", NULL);
  WebKitNetworkSession *session = webkit_network_session_new(data, cache);
  g_free(data); g_free(cache);
  return session;
}

static gboolean tachyon_terminate(gpointer data) {
  tachyon_file_picker_dispose_all();
  g_application_quit(G_APPLICATION(data));
  return G_SOURCE_CONTINUE;
}

static void tachyon_startup(GApplication *app, gpointer data) {
  (void)data;
  if (!tachyon_web_engine_ready()) {
    g_web_engine_too_old = TRUE;
    tachyon_record("engine.unavailable");
    return;
  }
  tachyon_companion_load();
  if (g_application_start != NULL && !g_application_start()) {
    g_application_failed = TRUE;
    tachyon_record("application.start.failed");
    return;
  }
  tachyon_menus_install(GTK_APPLICATION(app));
  tachyon_tray_install();
}

static void tachyon_icon_install(void) {
  gchar *resources = tachyon_resource_root();
  gchar *bundle = g_path_get_dirname(resources);
  gchar *icons = g_build_filename(bundle, "share", "icons", NULL);
  GtkIconTheme *theme = gtk_icon_theme_get_for_display(gdk_display_get_default());
  gtk_icon_theme_add_search_path(theme, icons);
  gtk_window_set_default_icon_name("__GTK_APP_ID__");
  int *sizes = gtk_icon_theme_get_icon_sizes(theme, "__GTK_APP_ID__");
  tachyon_record(sizes[0] != 0 ? "icon.loaded" : "icon.missing");
  g_free(sizes);
  g_free(icons);
  g_free(bundle);
  g_free(resources);
}

static void tachyon_activate(GtkApplication *app, gpointer data) {
  (void)data;
  if (g_application_failed) { g_application_quit(G_APPLICATION(app)); return; }
  if (g_native_window != NULL) { gtk_window_present(g_native_window); return; }
  if (g_web_engine_too_old) { tachyon_show_web_engine_message(app); return; }
  tachyon_record("controller.created");
  tachyon_icon_install();
  GtkWidget *window = gtk_application_window_new(app);
  g_native_window = GTK_WINDOW(window);
  g_object_add_weak_pointer(G_OBJECT(window), (gpointer *)&g_native_window);
  gtk_window_set_title(GTK_WINDOW(window), TACHYON_APP_NAME);
  gtk_application_window_set_show_menubar(GTK_APPLICATION_WINDOW(window), TRUE);
  g_signal_connect(window, "map", G_CALLBACK(tachyon_menus_mapped), NULL);
  g_signal_connect(window, "close-request", G_CALLBACK(tachyon_tray_close_request), NULL);
  tachyon_application_state_watch(GTK_WINDOW(window));
  tachyon_system_back_install(GTK_WINDOW(window));

  gchar *resources = tachyon_resource_root();
  gchar *bundle = g_build_filename(resources, "WebBundle", NULL);
  g_bundle_fd = open(bundle, O_RDONLY | O_CLOEXEC | O_DIRECTORY | O_NOFOLLOW);
  g_free(resources); g_free(bundle);
  if (g_bundle_fd < 0) { tachyon_record("bridge.unavailable"); return; }
  WebKitWebContext *context = webkit_web_context_new();
  webkit_web_context_register_uri_scheme(context, "tachyon", tachyon_scheme_request, NULL, NULL);
  WebKitSecurityManager *security = webkit_web_context_get_security_manager(context);
  webkit_security_manager_register_uri_scheme_as_secure(security, "tachyon");
  webkit_security_manager_register_uri_scheme_as_cors_enabled(security, "tachyon");
  WebKitNetworkSession *session = tachyon_network_session();
  WebKitUserContentManager *manager = webkit_user_content_manager_new();
  WebKitWebView *view = WEBKIT_WEB_VIEW(g_object_new(
      WEBKIT_TYPE_WEB_VIEW, "web-context", context, "network-session", session, "user-content-manager", manager, NULL));
  g_view = view;
  g_object_add_weak_pointer(G_OBJECT(view), (gpointer *)&g_view);

  WebKitSettings *settings = webkit_web_view_get_settings(view);
  webkit_settings_set_enable_javascript(settings, TRUE);
  webkit_settings_set_enable_developer_extras(settings, FALSE);
  webkit_settings_set_allow_file_access_from_file_urls(settings, FALSE);
  webkit_settings_set_allow_universal_access_from_file_urls(settings, FALSE);
  webkit_settings_set_enable_media_stream(settings, tachyon_media_granted());
  webkit_settings_set_media_playback_requires_user_gesture(settings, !tachyon_media_granted());
  tachyon_speaker_choice(settings);

  gchar *shim = g_strdup_printf(
      "if (location.protocol === 'tachyon:' && location.host === 'app' && window === window.top) {\n%s\n%s\n%s\n}\n",
      TACHYON_NATIVE_SHIM, TACHYON_FILE_PICKER_PAGE, tachyon_screen_share_page());
  WebKitUserScript *script = webkit_user_script_new(
      shim, WEBKIT_USER_CONTENT_INJECT_TOP_FRAME, WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_START,
      NULL, NULL);
  webkit_user_content_manager_add_script(manager, script);
  webkit_user_script_unref(script);
  g_free(shim);

  webkit_user_content_manager_register_script_message_handler_with_reply(manager, "tachyon", NULL);
  g_signal_connect(manager, "script-message-with-reply-received::tachyon",
                   G_CALLBACK(tachyon_on_host_call), view);
  g_signal_connect(view, "load-changed", G_CALLBACK(tachyon_on_load), NULL);
  g_signal_connect(view, "decide-policy", G_CALLBACK(tachyon_decide_policy), NULL);
  g_signal_connect(view, "create", G_CALLBACK(tachyon_create_view), NULL);
  g_signal_connect(view, "permission-request", G_CALLBACK(tachyon_permission_request), NULL);

  gtk_window_set_child(GTK_WINDOW(window), tachyon_title_bar_content(GTK_WINDOW(window), view, manager));
  tachyon_window_appearance(GTK_WINDOW(window), GTK_WIDGET(view));
  gtk_widget_set_hexpand(GTK_WIDGET(view), TRUE);
  gtk_widget_set_vexpand(GTK_WIDGET(view), TRUE);
  gtk_widget_set_can_focus(GTK_WIDGET(view), TRUE);
  gtk_accessible_update_property(GTK_ACCESSIBLE(view), GTK_ACCESSIBLE_PROPERTY_LABEL,
                                 TACHYON_APP_NAME, -1);

  gchar *uri = g_launch_target != NULL ? g_strdup(g_launch_target)
      : g_strdup_printf("tachyon://app%s%s", TACHYON_ENTRY_ROUTE,
                        g_str_has_suffix(TACHYON_ENTRY_ROUTE, "/") ? "" : "/");
  webkit_web_view_load_uri(view, uri);
  tachyon_record("bridge.ready");
  g_free(uri);

  gtk_window_present(GTK_WINDOW(window));
}

static void tachyon_open_links(GApplication *app, GFile **files, gint count, const gchar *hint, gpointer data) {
  (void)hint;
  (void)data;
  char target[TACHYON_PATH_LIMIT];
  for (gint index = 0; index < count; index++) {
    gchar *link = g_file_get_uri(files[index]);
    int opens = tachyon_deep_link_target(link, target, sizeof(target));
    g_free(link);
    if (!opens) continue;
    tachyon_record("link.opened");
    if (g_view != NULL) webkit_web_view_load_uri(g_view, target);
    else { g_free(g_launch_target); g_launch_target = g_strdup(target); }
  }
  tachyon_activate(GTK_APPLICATION(app), NULL);
}

static void tachyon_settle_web_storage(void) {
  if (g_view == NULL) return;
  if (g_native_window != NULL) gtk_widget_set_visible(GTK_WIDGET(g_native_window), FALSE);
  gint64 deadline = g_get_monotonic_time() + TACHYON_STORAGE_SETTLE_MS * G_TIME_SPAN_MILLISECOND;
  while (g_get_monotonic_time() < deadline) { if (!g_main_context_iteration(NULL, FALSE)) g_usleep(10000); }
}

static void tachyon_shutdown(GApplication *app, gpointer data) {
  (void)app;
  (void)data;
  tachyon_settle_web_storage();
  tachyon_tray_remove();
  tachyon_file_picker_dispose_all();
  tachyon_companion_dispose();
  tachyon_application_stop();
  tachyon_record("controller.destroyed");
  g_view = NULL;
  if (g_bundle_fd >= 0) { close(g_bundle_fd); g_bundle_fd = -1; }
}

int main(int argc, char **argv) {
  g_route = g_strdup(TACHYON_ENTRY_ROUTE);
  GtkApplication *app = gtk_application_new("__GTK_APP_ID__", G_APPLICATION_HANDLES_OPEN);
  g_signal_connect(app, "startup", G_CALLBACK(tachyon_startup), NULL);
  g_signal_connect(app, "activate", G_CALLBACK(tachyon_activate), NULL);
  g_signal_connect(app, "open", G_CALLBACK(tachyon_open_links), NULL);
  g_signal_connect(app, "shutdown", G_CALLBACK(tachyon_shutdown), NULL);
  g_unix_signal_add(SIGTERM, tachyon_terminate, app);
  g_unix_signal_add(SIGINT, tachyon_terminate, app);
  int status = g_application_run(G_APPLICATION(app), argc, argv);
  g_object_unref(app);
  g_free(g_route);
  g_free(g_launch_target);
  return status;
}
"#;
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::{c_source, desktop_entry, gtk_application_id};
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
    fn authored_values_that_look_like_placeholders_stay_text() {
        let mut named = application();
        named.name = String::from("__GTK_APP_ID__ __BUNDLE_ID__");
        let mut routed = index();
        routed.entry_route = String::from("/__NATIVE_SHIM__");
        let source = c_source(&named, &routed);
        assert!(source.contains(r#"#define TACHYON_APP_NAME "__GTK_APP_ID__ __BUNDLE_ID__""#));
        assert!(source.contains(r#"#define TACHYON_ENTRY_ROUTE "/__NATIVE_SHIM__""#));
    }

    #[test]
    fn the_host_is_a_gtk_window_around_one_web_view() {
        let source = c_source(&application(), &index());
        assert!(source.contains("gtk_application_window_new"));
        assert!(source.contains("webkit_web_view_load_uri"));
        assert!(source.contains("webkit_user_content_manager_register_script_message_handler"));
        assert!(source.contains("controller.created"));
        assert!(source.contains("controller.destroyed"));
        let engine_check =
            crate::native::linux_web_engine_check::LinuxWebEngineCheck::source(&application());
        assert!(source.contains(&engine_check));
        assert!(!source.replace(&engine_check, "").contains("gtk_label_new"));
        assert!(!source.contains("tachyon_build_node"));
        assert!(source.contains("webkit_web_context_register_uri_scheme"));
        assert!(source.contains("register_script_message_handler_with_reply"));
        assert!(source.contains("frame-src 'self'"));
        assert!(source.contains("O_NOFOLLOW"));
        assert!(source.contains("tachyon_payload_route_matches"));
        assert!(source.contains(
            "if (event == WEBKIT_LOAD_STARTED) {\n    tachyon_file_picker_dispose_all();\n    tachyon_recorder_dispose_all();\n    tachyon_companion_dispose();"
        ));
        assert!(source.contains("answer = operation && route != NULL"));
        assert!(!source.contains("file://%s"));
        assert!(!source.contains("set_allow_universal_access_from_file_urls(settings, TRUE)"));
    }

    #[test]
    fn the_linux_host_registers_the_paired_native_capability_adapter() {
        let source = c_source(&application(), &index());
        assert!(source.contains("tac_native_set_capability_adapter"));
        assert!(source.contains("set_adapter(tachyon_capability_call, tachyon_capability_free)"));
        assert!(source.contains("g_object_add_weak_pointer(G_OBJECT(window)"));
        assert!(!source.contains("__NATIVE_WINDOW_CONTROLS__"));
        assert!(!source.contains("__NATIVE_WINDOW_APPEARANCE__"));
        assert!(
            source.contains("tachyon_window_appearance(GTK_WINDOW(window), GTK_WIDGET(view));")
        );
        assert!(!source.contains("gtk_window_set_default_size(GTK_WINDOW(window), 1024, 768)"));
    }

    #[test]
    fn the_host_policy_allows_the_framework_inline_scripts_by_their_hash() {
        let source = c_source(&application(), &index());
        let hash = format!(
            "{} {}",
            crate::compiler::SpeculationRules::script_source(),
            crate::compiler::ViewTransitionGuard::script_source()
        );
        assert!(
            source.contains(&format!("script-src 'self' 'wasm-unsafe-eval' {hash};")),
            "{source}"
        );
    }

    #[test]
    fn the_largest_manifest_icon_becomes_the_window_icon_by_its_application_id() {
        let root = tempfile::tempdir().expect("root");
        let web = root.path().join("web");
        std::fs::create_dir_all(web.join("icons")).expect("icons");
        std::fs::write(web.join("icons/app-512.png"), b"largest icon").expect("512");
        let mut named = application();
        named.icons = vec![
            (512, String::from("/icons/app-512.png")),
            (192, String::from("/icons/app-192.png")),
        ];
        let bundle = root.path().join("NativeCatalog");
        super::stage_icon(&named, &web, &bundle).expect("stage");
        assert_eq!(
            std::fs::read(
                bundle.join("share/icons/hicolor/256x256/apps/dev.tachyon.native_catalog.png")
            )
            .expect("icon"),
            b"largest icon"
        );
        let source = c_source(&named, &index());
        for expected in [
            "gtk_icon_theme_add_search_path(theme, icons);",
            "gtk_window_set_default_icon_name(\"dev.tachyon.native_catalog\");",
            "int *sizes = gtk_icon_theme_get_icon_sizes(theme, \"dev.tachyon.native_catalog\");",
            "tachyon_record(sizes[0] != 0 ? \"icon.loaded\" : \"icon.missing\");",
            "tachyon_icon_install();\n  GtkWidget *window = gtk_application_window_new(app);",
        ] {
            assert!(source.contains(expected), "{expected}");
        }
    }

    #[test]
    fn a_gtk_application_id_and_desktop_entry_are_valid() {
        assert_eq!(
            gtk_application_id("dev.tachyon.native-catalog"),
            "dev.tachyon.native_catalog"
        );
        let entry = desktop_entry(&application());
        assert!(entry.contains("Exec=bin/NativeCatalog"));
        assert!(!entry.contains("Icon="));
        let mut named = application();
        named.icons = vec![(256, String::from("/icons/app-256.png"))];
        assert!(
            desktop_entry(&named)
                .contains("Exec=bin/NativeCatalog\nIcon=dev.tachyon.native_catalog\n")
        );
        assert!(entry.contains("Type=Application"));
        assert!(entry.contains("X-Tachyon-Version=1.0.0\nX-Tachyon-Build=1\n"));
    }
}

use yckr_core::native_tool_failure::native_tool_failure;
