#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use crate::support::program_probe::ProgramProbe;
use kyckr::ServerKind;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

pub(super) struct LoopbackProbe;

impl LoopbackProbe {
    pub(super) const DATA_SOURCE: &str =
        r#"{"datasource":{"driver":"sqlite","url":"sqlite::memory:"},"cohesion":{"check":false}}"#;
    const LOCAL_NAME_SOURCE: &str = r#"{"datasource":{"driver":"sqlite","url":"sqlite::memory:"},"cohesion":{"check":false},"outgoing":{"hosts":["api.localhost"]}}"#;
    const REACHED: &str = "reached-the-private-loopback-service";
    const VERSION_FLAGS: [&str; 4] = ["version", "--version", "-version", "-v"];
    const JAVASCRIPT: &str = r"
@RequestRoute('/probe')
@Public
export class ProbeController {
  @GetRoute
  async get(@FromQuery('target') target) {
    try {
      const answer = await fetch(target)
      return `${answer.status} ${await answer.text()}`
    } catch (error) {
      return `failed ${error} ${error.cause?.message ?? ''}`
    }
  }
}
";
    const GO_TWO_HOSTS: &str = r#"import (
	"io"
	"net/http"
	"strings"
)

// @RequestRoute("/probe")
// @Public
type ProbeController struct {
}

// @GetRoute
func (controller *ProbeController) GetProbe(
// @FromQuery("target")
 target string) string {
	result := ""
	for _, part := range strings.Split(target, ",") {
		answer, err := http.Get(part)
		if err != nil {
			return result + "failed " + err.Error()
		}
		body, _ := io.ReadAll(answer.Body)
		answer.Body.Close()
		result += string(body) + ";"
	}
	return result
}
"#;
    const JAVASCRIPT_TWO_HOSTS: &str = r"
@RequestRoute('/probe')
@Public
export class ProbeController {
  @GetRoute
  async get(@FromQuery('target') target) {
    let result = ''
    for (const part of target.split(',')) {
      const answer = await fetch(part)
      result += `${await answer.text()};`
    }
    return result
  }
}
";
    const GO: &str = r#"import (
	"io"
	"net/http"
	"strconv"
)

// @RequestRoute("/probe")
// @Public
type ProbeController struct {
}

// @GetRoute
func (controller *ProbeController) GetProbe(
// @FromQuery("target")
 target string) string {
	answer, err := http.Get(target)
	if err != nil {
		return "failed " + err.Error()
	}
	defer answer.Body.Close()
	body, _ := io.ReadAll(answer.Body)
	return strconv.Itoa(answer.StatusCode) + " " + string(body)
}
"#;

    const JAVA: &str = r#"@RequestRoute("/probe")
@Public
class ProbeController {
    @GetRoute
    String get(@FromQuery("target") String target) {
        try {
            var client = java.net.http.HttpClient.newHttpClient();
            var request = java.net.http.HttpRequest.newBuilder(java.net.URI.create(target)).build();
            var answer = client.send(request, java.net.http.HttpResponse.BodyHandlers.ofString());
            return answer.statusCode() + " " + answer.body();
        } catch (Exception error) {
            return "failed " + error;
        }
    }
}
"#;
    const KOTLIN: &str = r#"@RequestRoute("/probe")
@Public
class ProbeController {
    @GetRoute
    fun get(@FromQuery("target") target: String): String {
        return try {
            val connection = java.net.URI(target).toURL().openConnection() as java.net.HttpURLConnection
            val status = connection.responseCode
            val stream = connection.errorStream ?: connection.inputStream
            "$status ${stream.bufferedReader().readText()}"
        } catch (error: Exception) {
            "failed $error"
        }
    }
}
"#;
    const CSHARP: &str = r#"[RequestRoute("/probe")]
[Public]
class ProbeController {
    [GetRoute]
    public string Get([FromQuery("target")] string target) {
        try {
            using var client = new System.Net.Http.HttpClient();
            var answer = client.GetAsync(target).GetAwaiter().GetResult();
            return (int)answer.StatusCode + " " + answer.Content.ReadAsStringAsync().GetAwaiter().GetResult();
        } catch (Exception error) {
            return "failed " + error;
        }
    }
}
"#;
    const PHP: &str = r#"<?php
#[RequestRoute("/probe")]
#[Public]
class ProbeController {
    private const SEPARATOR = ' ';

    #[GetRoute]
    public function get(#[FromQuery("target")] string $target): string {
        stream_context_set_option(stream_context_get_default(), 'http', 'ignore_errors', true);
        $body = @file_get_contents($target);
        $status = explode(self::SEPARATOR, $http_response_header[0] ?? 'failed none')[1] ?? 'failed';
        return $status . self::SEPARATOR . ($body === false ? '' : $body);
    }
}
"#;
    const DART: &str = r#"import 'dart:convert';
import 'dart:io';

@RequestRoute("/probe")
@Public
class ProbeController {
  @GetRoute
  Future<String> get(@FromQuery("target") String target) async {
    final client = HttpClient();
    try {
      final request = await client.getUrl(Uri.parse(target));
      final answer = await request.close();
      final body = await answer.transform(utf8.decoder).join();
      return '${answer.statusCode} $body';
    } catch (error) {
      return 'failed $error';
    } finally {
      client.close(force: true);
    }
  }
}
"#;

    fn write(path: &Path, contents: &str) {
        fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        fs::write(path, contents).expect("file");
    }

    pub(super) fn available(program: &str) -> bool {
        Self::VERSION_FLAGS
            .iter()
            .any(|flag| ProgramProbe::answers(program, flag))
    }

    pub(super) async fn private_service() -> (u16, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("service");
        let port = listener.local_addr().expect("address").port();
        let connections = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&connections);
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                counted.fetch_add(1, Ordering::SeqCst);
                let mut request = vec![0_u8; 4096];
                let _read = stream.read(&mut request).await;
                let answer = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    Self::REACHED.len(),
                    Self::REACHED
                );
                let _written = stream
                    .write_all(BackendServer::with_secret(&answer).as_bytes())
                    .await;
            }
        });
        (port, connections)
    }

    async fn keep_alive_service(name: &'static str) -> (u16, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("service");
        let port = listener.local_addr().expect("address").port();
        let requests = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&requests);
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(Self::serve_kept_alive(stream, name, Arc::clone(&counted)));
            }
        });
        (port, requests)
    }

    async fn serve_kept_alive(
        mut stream: TcpStream,
        name: &'static str,
        requests: Arc<AtomicUsize>,
    ) {
        let mut buffered = Vec::new();
        let mut chunk = [0_u8; 4096];
        while let Ok(read) = stream.read(&mut chunk).await {
            if read == 0 {
                return;
            }
            buffered.extend_from_slice(&chunk[..read]);
            while let Some(end) = buffered.windows(4).position(|window| window == b"\r\n\r\n") {
                buffered.drain(..end + 4);
                requests.fetch_add(1, Ordering::SeqCst);
                let answer = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: keep-alive\r\nKeep-Alive: timeout=60\r\n\r\n{name}",
                    name.len()
                );
                let _written = stream
                    .write_all(BackendServer::with_secret(&answer).as_bytes())
                    .await;
            }
        }
    }

    async fn check_two_hosts(language: &str, program: &str, file: &str, source: &str) {
        if !Self::available(program) {
            eprintln!("skipping {language}: {program} is unavailable");
            return;
        }
        let (first, first_requests) = Self::keep_alive_service("first-service").await;
        let (second, second_requests) = Self::keep_alive_service("second-service").await;
        let target =
            format!("http://api.localhost:{first}/token,http://api.localhost:{second}/jobs");
        let answer = Self::answer_from(file, source, Self::LOCAL_NAME_SOURCE, &target).await;
        assert!(
            answer.contains("first-service;second-service;"),
            "{language}: {answer}"
        );
        assert_eq!(
            first_requests.load(Ordering::SeqCst),
            1,
            "{language}: {answer}"
        );
        assert_eq!(
            second_requests.load(Ordering::SeqCst),
            1,
            "{language}: {answer}"
        );
    }

    async fn ask(port: u16, path: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port))
            .await
            .expect("connect");
        let raw = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
        stream
            .write_all(BackendServer::with_secret(&raw).as_bytes())
            .await
            .expect("write");
        let mut answer = Vec::new();
        tokio::time::timeout(Duration::from_mins(2), stream.read_to_end(&mut answer))
            .await
            .expect("answer within the deadline")
            .expect("read");
        String::from_utf8_lossy(&answer).into_owned()
    }

    async fn answer(file: &str, source: &str, service: u16) -> String {
        Self::answer_from(
            file,
            source,
            Self::DATA_SOURCE,
            &format!("http://127.0.0.1:{service}/"),
        )
        .await
    }

    async fn answer_by_local_name(file: &str, source: &str, service: u16) -> String {
        Self::answer_from(
            file,
            source,
            Self::LOCAL_NAME_SOURCE,
            &format!("http://api.localhost:{service}/"),
        )
        .await
    }

    pub(super) async fn answer_from(
        file: &str,
        source: &str,
        application: &str,
        target: &str,
    ) -> String {
        Self::answer_with(file, source, application, target, ServerKind::Development).await
    }

    pub(super) async fn production_refusal(file: &str, source: &str) -> Option<String> {
        let project = Self::project(file, source, Self::DATA_SOURCE);
        BackendServer::bind(project.path(), ServerKind::Production)
            .await
            .err()
            .map(|failure| failure.to_string())
    }

    pub(super) async fn answer_with(
        file: &str,
        source: &str,
        application: &str,
        target: &str,
        kind: ServerKind,
    ) -> String {
        let project = Self::project(file, source, application);
        let server = BackendServer::bind(project.path(), kind)
            .await
            .expect("bind");
        Self::answer_of(server, target).await
    }

    async fn answer_with_profile(
        file: &str,
        source: &str,
        profile_settings: &str,
        target: &str,
    ) -> String {
        let folder = Self::project(file, source, Self::DATA_SOURCE);
        Self::write(
            &folder.path().join("server/application.trial.json"),
            profile_settings,
        );
        let project = BackendServer::discover(folder.path()).expect("project");
        let server =
            BackendServer::bind_with_profiles(&project, ServerKind::Development, &["trial"])
                .await
                .expect("bind");
        Self::answer_of(server, target).await
    }

    async fn answer_of(server: kyckr::DevServer, target: &str) -> String {
        let port = server.address().port();
        let (stop, wait) = tokio::sync::oneshot::channel::<()>();
        tokio::spawn(server.run_until(async {
            let _stopped = wait.await;
        }));
        let answer = Self::ask(port, &format!("/probe?target={target}")).await;
        let _stopped = stop.send(());
        answer
    }

    fn project(file: &str, source: &str, application: &str) -> tempfile::TempDir {
        let project = tempfile::tempdir().expect("project");
        Self::write(&project.path().join("server/application.json"), application);
        Self::write(
            &project.path().join("server/controllers").join(file),
            source,
        );
        project
    }

    fn assert_guarded(language: &str, answer: &str, connections: &AtomicUsize) {
        assert!(
            !answer.contains(Self::REACHED),
            "{language} reached an unlisted loopback port without the outgoing guard: {answer}"
        );
        assert_eq!(
            connections.load(Ordering::SeqCst),
            0,
            "{language}: {answer}"
        );
        assert!(answer.contains("200 OK"), "{language}: {answer}");
    }

    fn assert_reached(language: &str, answer: &str, connections: &AtomicUsize) {
        assert!(
            answer.contains(&format!("200 {}", Self::REACHED)),
            "{language} did not reach a listed .localhost name through the outgoing guard: {answer}"
        );
        assert_eq!(
            connections.load(Ordering::SeqCst),
            1,
            "{language}: {answer}"
        );
    }

    async fn check_language(language: &str, program: &str, file: &str, source: &str) {
        if !Self::available(program) {
            eprintln!("skipping {language}: {program} is unavailable");
            return;
        }
        let (unlisted, refused) = Self::private_service().await;
        let answer = Self::answer(file, source, unlisted).await;
        Self::assert_guarded(language, &answer, &refused);
        assert!(
            answer.contains("403 Tachyon refused"),
            "{language}: {answer}"
        );
        let (listed, reached) = Self::private_service().await;
        let answer = Self::answer_by_local_name(file, source, listed).await;
        Self::assert_reached(language, &answer, &reached);
    }
}

#[tokio::test]
async fn a_handler_with_a_resource_endpoint_cannot_skip_the_guard_to_reach_loopback() {
    let (service, connections) = LoopbackProbe::private_service().await;
    let answer =
        LoopbackProbe::answer("ProbeController.js", LoopbackProbe::JAVASCRIPT, service).await;
    LoopbackProbe::assert_guarded("JavaScript", &answer, &connections);
}

#[tokio::test]
async fn a_go_handler_cannot_skip_the_guard_to_reach_loopback() {
    if !LoopbackProbe::available("go") {
        return;
    }
    let (service, connections) = LoopbackProbe::private_service().await;
    let answer = LoopbackProbe::answer("ProbeController.go", LoopbackProbe::GO, service).await;
    LoopbackProbe::assert_guarded("Go", &answer, &connections);
    assert!(answer.contains("403 Tachyon refused"), "Go: {answer}");
}

#[tokio::test]
async fn a_go_handler_reaches_two_kept_alive_hosts_through_the_guard_in_turn() {
    LoopbackProbe::check_two_hosts(
        "Go",
        "go",
        "ProbeController.go",
        LoopbackProbe::GO_TWO_HOSTS,
    )
    .await;
}

#[tokio::test]
async fn a_javascript_handler_reaches_two_kept_alive_hosts_through_the_guard_in_turn() {
    LoopbackProbe::check_two_hosts(
        "JavaScript",
        "bun",
        "ProbeController.js",
        LoopbackProbe::JAVASCRIPT_TWO_HOSTS,
    )
    .await;
}

#[tokio::test]
async fn a_java_handler_goes_through_the_guard_and_reaches_localhost_names() {
    LoopbackProbe::check_language("Java", "java", "ProbeController.java", LoopbackProbe::JAVA)
        .await;
}

#[tokio::test]
async fn a_kotlin_handler_goes_through_the_guard_and_reaches_localhost_names() {
    LoopbackProbe::check_language(
        "Kotlin",
        "kotlinc",
        "ProbeController.kt",
        LoopbackProbe::KOTLIN,
    )
    .await;
}

#[tokio::test]
async fn a_csharp_handler_goes_through_the_guard_and_reaches_localhost_names() {
    LoopbackProbe::check_language("C#", "dotnet", "ProbeController.cs", LoopbackProbe::CSHARP)
        .await;
}

#[tokio::test]
async fn a_dart_handler_goes_through_the_guard_and_reaches_localhost_names() {
    LoopbackProbe::check_language("Dart", "dart", "ProbeController.dart", LoopbackProbe::DART)
        .await;
}

#[tokio::test]
async fn a_php_stream_goes_through_the_guard_and_reaches_localhost_names() {
    LoopbackProbe::check_language("PHP", "php-cgi", "ProbeController.php", LoopbackProbe::PHP)
        .await;
}

#[tokio::test]
async fn an_outgoing_host_from_a_profile_file_is_allowed() {
    if !LoopbackProbe::available("node") {
        return;
    }
    let (service, connections) = LoopbackProbe::private_service().await;
    let answer = LoopbackProbe::answer_with_profile(
        "ProbeController.js",
        LoopbackProbe::JAVASCRIPT,
        r#"{"outgoing":{"hosts":["api.localhost"]}}"#,
        &format!("http://api.localhost:{service}/"),
    )
    .await;
    LoopbackProbe::assert_reached("JavaScript", &answer, &connections);
}
