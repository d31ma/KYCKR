#![allow(clippy::expect_used)]

use super::backend_server::BackendServer;
use super::program_probe::ProgramProbe;
use super::toolchain::Toolchain;
use kyckr::ServerKind;
use serde_json::Value;
use std::net::{IpAddr, TcpListener};
use std::path::Path;
use std::time::Duration;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;

pub struct AddressProject {
    root: tempfile::TempDir,
    host: IpAddr,
    port: u16,
}

impl AddressProject {
    pub const NO_PROXY: &'static str = "[]";
    pub const LOOPBACK_PROXY: &'static str = r#"["127.0.0.1", "10.0.0.0/8"]"#;
    const LOOPBACK: &'static str = "127.0.0.1";
    const ANSWER_DEADLINE: Duration = Duration::from_mins(2);
    const HEAD_BYTES: usize = 1024;
    const STREAMS_PER_CLIENT: usize = 16;
    const SCRIPT: &'static str = "@RequestRoute('/PATH-script')\n@Public\nexport class NAMEScriptController {\n  @GetRoute\n  get(@FromHeader('x-forwarded-for') forwardedFor, @FromHeader('x-real-ip') realIp, @FromHeader('forwarded') forwarded, @FromHeader('x-forwarded-proto') proto) {\n    return { forwardedFor, realIp, forwarded, proto }\n  }\n}\n";
    const GO: &'static str = "import \"net/http\"\n\n// @RequestRoute(\"/PATH-go\")\n// @Public\ntype NAMEGoController struct {\n}\n\n// @GetRoute\nfunc (controller *NAMEGoController) GetPeer(request *http.Request) map[string]string {\n\treturn map[string]string{\"remote\": request.RemoteAddr, \"forwardedFor\": request.Header.Get(\"X-Forwarded-For\"), \"realIp\": request.Header.Get(\"X-Real-IP\")}\n}\n";
    const PHP: &'static str = "<?php\n#[RequestRoute('/PATH-php')]\n#[Public]\nfinal class NAMEPhpController\n{\n    #[GetRoute]\n    public function getPeer(): string\n    {\n        return 'address=' . $_SERVER['HTTP_X_REAL_IP'] . ';host=' . ($_SERVER['HTTP_X_FORWARDED_HOST'] ?? 'none');\n    }\n}\n";
    const TOPIC: &'static str = "/**\n * @Topic\n * @Public\n * @typedef {Object} Chat\n * @property {string} message\n */\nexport {}\n";

    pub fn create(proxies: &str, host: &str) -> Option<Self> {
        let usable = [
            Self::usable("node", "--version"),
            Self::usable("go", "version"),
        ];
        (usable == [true, true]).then(|| {
            let project = Self::empty(
                proxies,
                host,
                r#""GroupScriptController","GroupGoController""#,
            );
            project.write_pair("ScriptController.js", Self::SCRIPT);
            project.write_pair("GoController.go", Self::GO);
            project
        })
    }

    pub fn create_php() -> Option<Self> {
        Self::usable("php-cgi", "--version").then(|| {
            let project = Self::empty(Self::NO_PROXY, Self::LOOPBACK, r#""GroupPhpController""#);
            project.write_pair("PhpController.php", Self::PHP);
            project
        })
    }

    pub fn create_topic() -> Option<Self> {
        Self::usable("node", "--version").then(|| {
            let project = Self::empty(
                Self::LOOPBACK_PROXY,
                Self::LOOPBACK,
                r#""GroupScriptController""#,
            );
            project.write_pair("ScriptController.js", Self::SCRIPT);
            project.write("server/models/Chat.js", Self::TOPIC);
            project
        })
    }

    pub async fn ask_group(&self, headers: &str) -> (Value, Value) {
        let server = self.start().await;
        let script = self.on_group("/group-script", headers).await;
        let go = self.on_group("/group-go", headers).await;
        server.stop().await;
        (Self::json(&script), Self::json(&go))
    }

    pub async fn ask_both(&self, main: &str, group: &str) -> ([Value; 2], [Value; 2]) {
        let server = self.start().await;
        let main_script = server.exchange(&Self::get("/main-script", main)).await;
        let main_go = server.exchange(&Self::get("/main-go", main)).await;
        let group_script = self.on_group("/group-script", group).await;
        let group_go = self.on_group("/group-go", group).await;
        server.stop().await;
        (
            [Self::json(&main_script), Self::json(&main_go)],
            [Self::json(&group_script), Self::json(&group_go)],
        )
    }

    pub async fn ask_php(&self, headers: &str) -> (String, String) {
        let server = self.start().await;
        let main = server.exchange(&Self::get("/main-php", headers)).await;
        let group = self.on_group("/group-php", headers).await;
        server.stop().await;
        (main, group)
    }

    pub async fn last_topic_answer(&self) -> String {
        let server = self.start().await;
        let mut held = Vec::new();
        for number in 0..Self::STREAMS_PER_CLIENT {
            held.push(self.open_topic(number).await);
        }
        let (_last, answer) = self.open_topic(Self::STREAMS_PER_CLIENT).await;
        drop(held);
        server.stop().await;
        answer
    }

    async fn open_topic(&self, number: usize) -> (TcpStream, String) {
        let headers = format!("X-Real-IP: 203.0.113.{number}\r\n");
        let request = Self::get("/.tachyon/topics/chat", &headers);
        let mut stream = TcpStream::connect((self.host, self.port))
            .await
            .expect("connect");
        stream.write_all(request.as_bytes()).await.expect("request");
        let mut head = vec![0_u8; Self::HEAD_BYTES];
        let read = tokio::time::timeout(Self::ANSWER_DEADLINE, stream.read(&mut head))
            .await
            .expect("answer deadline")
            .expect("answer");
        head.truncate(read);
        (stream, String::from_utf8_lossy(&head).into_owned())
    }

    fn usable(program: &str, flag: &str) -> bool {
        let found = ProgramProbe::answers(program, flag);
        Toolchain::checked(program, found)
    }

    fn empty(proxies: &str, host: &str, controllers: &str) -> Self {
        let host: IpAddr = host.parse().expect("host");
        let listener = TcpListener::bind((host, 0)).expect("listener");
        let port = listener.local_addr().expect("address").port();
        let root = tempfile::tempdir().expect("project");
        let project = Self { root, host, port };
        project.write(
            "server/application.json",
            &format!(
                r#"{{"cohesion":{{"check":false}},"duplication":{{"check":false}},"constants":{{"check":false}},"server":{{"proxies":{proxies}}},"listeners":{{"second":{{"port":{port},"host":"{host}","controllers":[{controllers}],"hosts":["second.example.test"]}}}}}}"#
            ),
        );
        project
    }

    fn write_pair(&self, file: &str, source: &str) {
        for name in ["Main", "Group"] {
            self.write(
                &format!("server/controllers/{name}{file}"),
                &source
                    .replace("NAME", name)
                    .replace("PATH", &name.to_lowercase()),
            );
        }
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.root.path().join(relative);
        let folder = path.parent().map(Path::to_path_buf).expect("folder");
        std::fs::create_dir_all(folder).expect("folder");
        std::fs::write(path, text).expect("file");
    }

    async fn start(&self) -> BackendServer {
        BackendServer::start(self.root.path(), ServerKind::Development).await
    }

    async fn on_group(&self, path: &str, headers: &str) -> String {
        BackendServer::exchange_at((self.host, self.port).into(), &Self::get(path, headers)).await
    }

    fn get(path: &str, headers: &str) -> String {
        format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n{headers}Connection: close\r\n\r\n")
    }

    fn json(answer: &str) -> Value {
        let start = answer.find('{').unwrap_or_default();
        let end = answer.rfind('}').map_or(start, |end| end + 1);
        serde_json::from_str(&answer[start..end])
            .unwrap_or_else(|_| Value::String(answer.to_owned()))
    }
}
