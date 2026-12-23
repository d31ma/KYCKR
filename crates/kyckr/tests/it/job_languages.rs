#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use crate::support::one_test_per_case::one_test_per_case;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use kyckr::{BackendBinding, BackendLife, DevServer, ServerHost, ServerKind};
use serde_json::Value;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;
use yckr_source::application::ServerOverrides;

struct JobLanguage {
    extension: &'static str,
    programs: &'static [(&'static str, &'static str)],
    files: &'static [(&'static str, &'static str)],
}

impl JobLanguage {
    const ALL: [Self; 15] = [
        Self {
            extension: "java",
            programs: &[("java", "-version"), ("javac", "-version")],
            files: &[
                (
                    "server/models/Mirror.java",
                    r"record Mirror(String name) {}
",
                ),
                (
                    "server/models/Run.java",
                    r"record Run(String id, String state) {}
",
                ),
                (
                    "server/models/Endpoint.java",
                    r"record Endpoint(String host, long port) {}
",
                ),
                (
                    "server/controllers/MirrorsController.java",
                    r#"import java.util.List;
import models.Endpoint;
import models.Mirror;
import models.Run;

@RequestRoute("/mirrors")
@Allow(Admin.class)
class MirrorsController {
    @PostRoute
    @StartsJob("mirror")
    Mirror postMirror(@FromBody Mirror input) {
        return input;
    }

    @GetRoute
    List<Run> getMirrors(@FromJobs("mirror") List<Run> runs) {
        return runs;
    }

    @PostRoute("/hosts")
    @ChangesOutgoingHosts("buckets")
    List<Endpoint> postHosts(@FromBody List<Endpoint> hosts) {
        return hosts;
    }
}
"#,
                ),
            ],
        },
        Self {
            extension: "groovy",
            programs: &[("java", "-version"), ("groovyc", "--version")],
            files: &[
                (
                    "server/models/Mirror.groovy",
                    r"record Mirror(String name) {}
",
                ),
                (
                    "server/models/Run.groovy",
                    r"record Run(String id, String state) {}
",
                ),
                (
                    "server/models/Endpoint.groovy",
                    r"record Endpoint(String host, long port) {}
",
                ),
                (
                    "server/controllers/MirrorsController.groovy",
                    r#"import models.Endpoint
import models.Mirror
import models.Run

@RequestRoute('/mirrors')
@Allow(Admin.class)
class MirrorsController {
    @PostRoute
    @StartsJob('mirror')
    Mirror postMirror(@FromBody Mirror input) {
        return input
    }

    @GetRoute
    List<Run> getMirrors(@FromJobs('mirror') List<Run> runs) {
        return runs
    }

    @PostRoute("/hosts")
    @ChangesOutgoingHosts('buckets')
    List<Endpoint> postHosts(@FromBody List<Endpoint> hosts) {
        return hosts
    }
}
"#,
                ),
            ],
        },
        Self {
            extension: "hpp",
            programs: &[("clang++", "--version")],
            files: &[
                (
                    "server/models/Mirror.hpp",
                    r"#pragma once
#include <string>

struct Mirror {
    std::string name;
};
",
                ),
                (
                    "server/models/Run.hpp",
                    r"#pragma once
#include <string>

struct Run {
    std::string id;
    std::string state;
};
",
                ),
                (
                    "server/models/Endpoint.hpp",
                    r"#pragma once
#include <cstdint>
#include <string>

struct Endpoint {
    std::string host;
    std::int64_t port = 0;
};
",
                ),
                (
                    "server/controllers/MirrorsController.hpp",
                    r#"#pragma once
#include <vector>
#include "../models/Endpoint.hpp"
#include "../models/Mirror.hpp"
#include "../models/Run.hpp"

class [[RequestRoute("/mirrors")]] [[Allow(Admin)]] MirrorsController {
public:
    [[PostRoute]]
    [[StartsJob("mirror")]]
    Mirror postMirror([[FromBody]] const Mirror& input) {
        return input;
    }

    [[GetRoute]]
    std::vector<Run> getMirrors([[FromJobs("mirror")]] std::vector<Run> runs) {
        return runs;
    }

    [[PostRoute("/hosts")]]
    [[ChangesOutgoingHosts("buckets")]]
    std::vector<Endpoint> postHosts([[FromBody]] std::vector<Endpoint> hosts) {
        return hosts;
    }
};
"#,
                ),
            ],
        },
        Self {
            extension: "cs",
            programs: &[("dotnet", "--version")],
            files: &[
                (
                    "server/models/Mirror.cs",
                    r"public record Mirror(string Name);
",
                ),
                (
                    "server/models/Run.cs",
                    r"public record Run(string Id, string State);
",
                ),
                (
                    "server/models/Endpoint.cs",
                    r"public record Endpoint(string Host, long Port);
",
                ),
                (
                    "server/controllers/MirrorsController.cs",
                    r#"using System.Collections.Generic;
using Models;

[RequestRoute("/mirrors")]
[Allow(typeof(Admin))]
class MirrorsController {
    [PostRoute]
    [StartsJob("mirror")]
    public Mirror PostMirror([FromBody] Mirror input) {
        return input;
    }

    [GetRoute]
    public List<Run> GetMirrors([FromJobs("mirror")] List<Run> runs) {
        return runs;
    }

    [PostRoute("/hosts")]
    [ChangesOutgoingHosts("buckets")]
    public List<Endpoint> PostHosts([FromBody] List<Endpoint> hosts) {
        return hosts;
    }
}
"#,
                ),
            ],
        },
        Self {
            extension: "fs",
            programs: &[("dotnet", "--version")],
            files: &[
                (
                    "server/models/Mirror.fs",
                    r"type Mirror = { Name: string }
",
                ),
                (
                    "server/models/Run.fs",
                    r"type Run = { Id: string; State: string }
",
                ),
                (
                    "server/models/Endpoint.fs",
                    r"type Endpoint = { Host: string; Port: int64 }
",
                ),
                (
                    "server/controllers/MirrorsController.fs",
                    r#"open Models

[<RequestRoute("/mirrors")>]
[<Allow(typeof<Admin>)>]
type MirrorsController() =
    [<PostRoute>]
    [<StartsJob("mirror")>]
    member this.PostMirror([<FromBody>] input: Mirror) : Mirror =
        input

    [<GetRoute>]
    member this.GetMirrors([<FromJobs("mirror")>] runs: Run list) : Run list =
        runs

    [<PostRoute("/hosts")>]
    [<ChangesOutgoingHosts("buckets")>]
    member this.PostHosts([<FromBody>] hosts: Endpoint list) : Endpoint list =
        hosts
"#,
                ),
            ],
        },
        Self {
            extension: "js",
            programs: &[("node", "--version")],
            files: &[
                (
                    "server/models/Mirror.js",
                    r"/**
 * @typedef {Object} Mirror
 * @property {string} name
 */
export {}
",
                ),
                (
                    "server/models/Run.js",
                    r"/**
 * @typedef {Object} Run
 * @property {string} id
 * @property {string} state
 * @property {number|null} started
 * @property {number|null} ended
 */
export {}
",
                ),
                (
                    "server/models/Endpoint.js",
                    r"/**
 * @typedef {Object} Endpoint
 * @property {string} host
 * @property {number} port
 */
export {}
",
                ),
                (
                    "server/controllers/MirrorsController.js",
                    r#"@RequestRoute("/mirrors")
@Allow(Admin)
export class MirrorsController {
  /**
   * @param {Mirror} input
   * @returns {Mirror}
   */
  @PostRoute
  @StartsJob("mirror")
  postMirror(@FromBody input) {
    return input
  }

  /**
   * @param {Run[]} runs
   * @returns {Run[]}
   */
  @GetRoute
  getMirrors(@FromJobs("mirror") runs) {
    return runs
  }

  /**
   * @param {Endpoint[]} hosts
   * @returns {Endpoint[]}
   */
  @PostRoute("/hosts")
  @ChangesOutgoingHosts("buckets")
  postHosts(@FromBody hosts) {
    return hosts
  }
}
"#,
                ),
            ],
        },
        Self {
            extension: "ts",
            programs: &[("node", "--version")],
            files: &[
                (
                    "server/models/Mirror.ts",
                    r"export interface Mirror {
  name: string;
}
",
                ),
                (
                    "server/models/Run.ts",
                    r"export interface Run {
  id: string;
  state: string;
  started: number | null;
  ended: number | null;
}
",
                ),
                (
                    "server/models/Endpoint.ts",
                    r"export interface Endpoint {
  host: string;
  port: number;
}
",
                ),
                (
                    "server/controllers/MirrorsController.ts",
                    r#"import type { Endpoint } from '/models/Endpoint.ts';
import type { Mirror } from '/models/Mirror.ts';
import type { Run } from '/models/Run.ts';

@RequestRoute("/mirrors")
@Allow(Admin)
export class MirrorsController {
  @PostRoute
  @StartsJob("mirror")
  postMirror(@FromBody input: Mirror): Mirror {
    return input
  }

  @GetRoute
  getMirrors(@FromJobs("mirror") runs: Run[]): Run[] {
    return runs
  }

  @PostRoute("/hosts")
  @ChangesOutgoingHosts("buckets")
  postHosts(@FromBody hosts: Endpoint[]): Endpoint[] {
    return hosts
  }
}
"#,
                ),
            ],
        },
        Self {
            extension: "kt",
            programs: &[("java", "-version"), ("kotlinc", "-version")],
            files: &[
                (
                    "server/models/Mirror.kt",
                    r"data class Mirror(val name: String)
",
                ),
                (
                    "server/models/Run.kt",
                    r"data class Run(val id: String, val state: String)
",
                ),
                (
                    "server/models/Endpoint.kt",
                    r"data class Endpoint(val host: String, val port: Long)
",
                ),
                (
                    "server/controllers/MirrorsController.kt",
                    r#"import models.Endpoint
import models.Mirror
import models.Run

@RequestRoute("/mirrors")
@Allow(Admin::class)
class MirrorsController {
    @PostRoute
    @StartsJob("mirror")
    fun postMirror(@FromBody input: Mirror): Mirror {
        return input
    }

    @GetRoute
    fun getMirrors(@FromJobs("mirror") runs: List<Run>): List<Run> {
        return runs
    }

    @PostRoute("/hosts")
    @ChangesOutgoingHosts("buckets")
    fun postHosts(@FromBody hosts: List<Endpoint>): List<Endpoint> {
        return hosts
    }
}
"#,
                ),
            ],
        },
        Self {
            extension: "dart",
            programs: &[("dart", "--version")],
            files: &[
                (
                    "server/models/Mirror.dart",
                    r"class Mirror {
  final String name;

  const Mirror(this.name);
}
",
                ),
                (
                    "server/models/Run.dart",
                    r"class Run {
  final String id;
  final String state;

  const Run(this.id, this.state);
}
",
                ),
                (
                    "server/models/Endpoint.dart",
                    r"class Endpoint {
  final String host;
  final int port;

  const Endpoint(this.host, this.port);
}
",
                ),
                (
                    "server/controllers/MirrorsController.dart",
                    r#"import 'models/Endpoint.dart';
import 'models/Mirror.dart';
import 'models/Run.dart';

@RequestRoute("/mirrors")
@Allow(Admin)
class MirrorsController {
  @PostRoute
  @StartsJob("mirror")
  Mirror postMirror(@FromBody Mirror input) {
    return input;
  }

  @GetRoute
  List<Run> getMirrors(@FromJobs("mirror") List<Run> runs) {
    return runs;
  }

  @PostRoute("/hosts")
  @ChangesOutgoingHosts("buckets")
  List<Endpoint> postHosts(@FromBody List<Endpoint> hosts) {
    return hosts;
  }
}
"#,
                ),
            ],
        },
        Self {
            extension: "php",
            programs: &[("php-cgi", "--version")],
            files: &[
                (
                    "server/models/Mirror.php",
                    r"<?php
class Mirror {
    public function __construct(public string $name) {}
}
",
                ),
                (
                    "server/models/Run.php",
                    r"<?php
class Run {
    public function __construct(public string $id, public string $state) {}
}
",
                ),
                (
                    "server/models/Endpoint.php",
                    r"<?php
class Endpoint {
    public function __construct(public string $host, public int $port) {}
}
",
                ),
                (
                    "server/controllers/MirrorsController.php",
                    r#"<?php
use Models\Endpoint;
use Models\Mirror;
use Models\Run;

#[RequestRoute("/mirrors")]
#[Allow(Admin::class)]
class MirrorsController {
    #[PostRoute]
    #[StartsJob("mirror")]
    public function postMirror(#[FromBody] Mirror $input): Mirror {
        return $input;
    }

    /**
     * @param list<Run> $runs
     * @return list<Run>
     */
    #[GetRoute]
    public function getMirrors(#[FromJobs("mirror")] array $runs): array {
        return $runs;
    }

    /**
     * @param list<Endpoint> $hosts
     * @return list<Endpoint>
     */
    #[PostRoute("/hosts")]
    #[ChangesOutgoingHosts("buckets")]
    public function postHosts(#[FromBody] array $hosts): array {
        return $hosts;
    }
}
"#,
                ),
            ],
        },
        Self {
            extension: "rb",
            programs: &[("ruby", "--version")],
            files: &[
                (
                    "server/models/Mirror.rb",
                    r"# @!attribute [r] name
#   @return [String]
Mirror = Data.define(:name)
",
                ),
                (
                    "server/models/Run.rb",
                    r"# @!attribute [r] id
#   @return [String]
# @!attribute [r] state
#   @return [String]
Run = Data.define(:id, :state)
",
                ),
                (
                    "server/models/Endpoint.rb",
                    r"# @!attribute [r] host
#   @return [String]
# @!attribute [r] port
#   @return [Integer]
Endpoint = Data.define(:host, :port)
",
                ),
                (
                    "server/controllers/MirrorsController.rb",
                    r#"#[RequestRoute("/mirrors")]
#[Allow(Admin)]
class MirrorsController
  # @param input [Mirror]
  # @return [Mirror]
  #[PostRoute]
  #[StartsJob("mirror")]
  def post_mirror(
    #[FromBody]
    input
  )
    input
  end

  # @param runs [Array<Run>]
  # @return [Array<Run>]
  #[GetRoute]
  def get_mirrors(
    #[FromJobs("mirror")]
    runs
  )
    runs
  end

  # @param hosts [Array<Endpoint>]
  # @return [Array<Endpoint>]
  #[PostRoute("/hosts")]
  #[ChangesOutgoingHosts("buckets")]
  def post_hosts(
    #[FromBody]
    hosts
  )
    hosts
  end
end
"#,
                ),
            ],
        },
        Self {
            extension: "py",
            programs: &[("python3", "--version")],
            files: &[
                (
                    "server/models/Mirror.py",
                    r"from dataclasses import dataclass


@dataclass
class Mirror:
    name: str
",
                ),
                (
                    "server/models/Run.py",
                    r"from dataclasses import dataclass


@dataclass
class Run:
    id: str
    state: str
",
                ),
                (
                    "server/models/Endpoint.py",
                    r"from dataclasses import dataclass


@dataclass
class Endpoint:
    host: str
    port: int
",
                ),
                (
                    "server/controllers/MirrorsController.py",
                    r#"from typing import Annotated
from models import Endpoint, Mirror, Run


@request_route("/mirrors")
@allow(Admin)
class MirrorsController:
    @post_route
    @starts_job("mirror")
    def post_mirror(self, input: Annotated[Mirror, from_body]) -> Mirror:
        return input

    @get_route
    def get_mirrors(self, runs: Annotated[list[Run], from_jobs("mirror")]) -> list[Run]:
        return runs

    @post_route("/hosts")
    @changes_outgoing_hosts("buckets")
    def post_hosts(self, hosts: Annotated[list[Endpoint], from_body]) -> list[Endpoint]:
        return hosts
"#,
                ),
            ],
        },
        Self {
            extension: "go",
            programs: &[("go", "version")],
            files: &[
                (
                    "server/models/Mirror.go",
                    r#"type Mirror struct {
	Name string `json:"name"`
}
"#,
                ),
                (
                    "server/models/Run.go",
                    r#"type Run struct {
	Id    string `json:"id"`
	State string `json:"state"`
}
"#,
                ),
                (
                    "server/models/Endpoint.go",
                    r#"type Endpoint struct {
	Host string `json:"host"`
	Port int64  `json:"port"`
}
"#,
                ),
                (
                    "server/controllers/MirrorsController.go",
                    r#"// @RequestRoute("/mirrors")
// @Allow(Admin)
type MirrorsController struct {
}

// @PostRoute
// @StartsJob("mirror")
func (controller *MirrorsController) PostMirror(
	// @FromBody
	input Mirror,
) Mirror {
	return input
}

// @GetRoute
func (controller *MirrorsController) GetMirrors(
	// @FromJobs("mirror")
	runs []Run,
) []Run {
	return runs
}

// @PostRoute("/hosts")
// @ChangesOutgoingHosts("buckets")
func (controller *MirrorsController) PostHosts(
	// @FromBody
	hosts []Endpoint,
) []Endpoint {
	return hosts
}
"#,
                ),
            ],
        },
        Self {
            extension: "rs",
            programs: &[("rustc", "--version")],
            files: &[
                (
                    "server/models/Mirror.rs",
                    r"pub struct Mirror {
    pub name: String,
}
",
                ),
                (
                    "server/models/Run.rs",
                    r"pub struct Run {
    pub id: String,
    pub state: String,
}
",
                ),
                (
                    "server/models/Endpoint.rs",
                    r"pub struct Endpoint {
    pub host: String,
    pub port: i64,
}
",
                ),
                (
                    "server/controllers/MirrorsController.rs",
                    r#"use crate::models::{Endpoint, Mirror, Run};

#[RequestRoute("/mirrors")]
#[Allow(Admin)]
struct MirrorsController {}
impl MirrorsController {
    fn new() -> Self { Self {} }

    #[PostRoute]
    #[StartsJob("mirror")]
    fn post_mirror(&self, #[FromBody] input: Mirror) -> Mirror {
        input
    }

    #[GetRoute]
    fn get_mirrors(&self, #[FromJobs("mirror")] runs: Vec<Run>) -> Vec<Run> {
        runs
    }

    #[PostRoute("/hosts")]
    #[ChangesOutgoingHosts("buckets")]
    fn post_hosts(&self, #[FromBody] hosts: Vec<Endpoint>) -> Vec<Endpoint> {
        hosts
    }
}
"#,
                ),
            ],
        },
        Self {
            extension: "lua",
            programs: &[("lua", "-v")],
            files: &[
                (
                    "server/models/Mirror.lua",
                    r"---@class Mirror
---@field name string
Mirror = {}
",
                ),
                (
                    "server/models/Run.lua",
                    r"---@class Run
---@field id string
---@field state string
Run = {}
",
                ),
                (
                    "server/models/Endpoint.lua",
                    r"---@class Endpoint
---@field host string
---@field port integer
Endpoint = {}
",
                ),
                (
                    "server/controllers/MirrorsController.lua",
                    r#"-- @RequestRoute("/mirrors")
-- @Allow(Admin)
---@class MirrorsController
MirrorsController = {}

---@param input Mirror
---@return Mirror
-- @PostRoute
-- @StartsJob("mirror")
function MirrorsController:post_mirror(
  -- @FromBody
  input
)
  return input
end

---@param runs Run[]
---@return Run[]
-- @GetRoute
function MirrorsController:get_mirrors(
  -- @FromJobs("mirror")
  runs
)
  return runs
end

---@param hosts Endpoint[]
---@return Endpoint[]
-- @PostRoute("/hosts")
-- @ChangesOutgoingHosts("buckets")
function MirrorsController:post_hosts(
  -- @FromBody
  hosts
)
  return hosts
end
"#,
                ),
            ],
        },
    ];

    fn named(extension: &str) -> &'static Self {
        Self::ALL
            .iter()
            .find(|language| language.extension == extension)
            .unwrap_or_else(|| panic!("no job language uses .{extension}"))
    }

    fn available(&self) -> bool {
        let found = self.programs.iter().all(|(program, flag)| {
            Toolchain::checked(program, ProgramProbe::answers(program, flag))
        });
        if !found {
            eprintln!(
                "skipping {} job languages: missing one of {:?}",
                self.extension, self.programs
            );
        }
        found
    }
}

struct JobLanguageProject {
    root: tempfile::TempDir,
}

impl JobLanguageProject {
    const FREE_PORT: u16 = 0;
    const GROUP: &'static str = "buckets";
    const SERVICE_PORT: u16 = 9000;
    const ADMIN_KEY: &'static str = "admin";
    const INPUT: &'static str = "{\"name\":\"photos\"}";
    const HOSTS: &'static str = "[{\"host\":\"10.255.255.1\",\"port\":9000}]";
    const HOST: &'static str = "10.255.255.1";
    const RECORDS: &'static str = "data/jobs/records";
    const LIST_FILE: &'static str = "data/outgoing/buckets.json";
    const ANSWER_DEADLINE: Duration = Duration::from_mins(5);
    const STATE_DEADLINE: Duration = Duration::from_mins(2);
    const POLL: Duration = Duration::from_millis(100);
    const SHARED: [(&'static str, &'static str); 4] = [
        ("server/roles/Admin.js", "export default class Admin {}\n"),
        (
            "server/controllers/AppIdentityProvider.js",
            "@IdentityProvider\nexport class AppIdentityProvider {\n  identify(@FromHeader(\"x-key\") key) {\n    return this.#verdict(key)\n  }\n\n  #verdict(key) {\n    if (key === 'admin') {\n      return { user: 'ops-admin', roles: ['Admin'] }\n    }\n    return null\n  }\n}\n",
        ),
        (
            "server/workers/mirror.ts",
            "@Job({\"mostseconds\":60})\nexport class Handler {\n  static POST(mirror: Mirror) {\n    return { ok: mirror.name }\n  }\n}\n",
        ),
        (
            "server/models/Mirror.ts",
            "export interface Mirror {\n  name: string;\n}\n",
        ),
    ];

    fn create(language: &JobLanguage) -> Self {
        let project = Self {
            root: tempfile::tempdir().expect("project"),
        };
        for (relative, source) in Self::SHARED.iter().chain(language.files) {
            project.write(relative, source);
        }
        let application = serde_json::json!({
            "datasource": { "driver": "sqlite", "url": "sqlite::memory:" },
            "cohesion": { "check": false },
            "outgoing": { "runtime": { Self::GROUP: {
                "ports": [Self::SERVICE_PORT],
                "networks": ["10.0.0.0/8"],
                "most": 4
            } } }
        });
        project.write("server/application.json", &application.to_string());
        project
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.root.path().join(relative);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("file");
    }

    async fn bind(&self) -> Result<DevServer, kyckr::Failure> {
        let project = BackendServer::discover(self.root.path())?;
        let overrides = ServerOverrides {
            profiles: Vec::new(),
            host: Some(ServerHost::from(IpAddr::V4(Ipv4Addr::LOCALHOST))),
            port: Some(Self::FREE_PORT),
        };
        let application = project.load_application_for_server(&overrides)?;
        kyckr::cache::ensure_runtime()?;
        let floors = kyckr::OperatorFloors {
            runtime_hosts: vec![Self::GROUP.to_owned()],
            ..kyckr::OperatorFloors::default()
        };
        let binding = BackendBinding {
            kind: ServerKind::Development,
            application,
            secret: String::from(BackendServer::SECRET),
            port: Self::FREE_PORT,
            life: Arc::new(BackendLife::new()),
            floors,
        };
        DevServer::bind_backend_for(&project, binding).await
    }

    async fn send(port: u16, method: &str, path: &str, body: &str) -> String {
        let raw = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nx-key: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            Self::ADMIN_KEY,
            body.len()
        );
        let mut stream = TcpStream::connect(("127.0.0.1", port))
            .await
            .expect("connect");
        let raw = BackendServer::with_secret(&raw);
        stream.write_all(raw.as_bytes()).await.expect("write");
        let mut answer = Vec::new();
        tokio::time::timeout(Self::ANSWER_DEADLINE, stream.read_to_end(&mut answer))
            .await
            .expect("answer within the deadline")
            .expect("read");
        String::from_utf8_lossy(&answer).into_owned()
    }

    fn json_body(answer: &str, status: &str) -> Value {
        let (head, body) = answer.split_once("\r\n\r\n").expect("HTTP answer");
        assert!(head.starts_with(status), "{answer}");
        serde_json::from_str(body).unwrap_or_else(|_| panic!("json answer: {answer}"))
    }

    fn state(&self, id: &str) -> Option<String> {
        let path = self
            .root
            .path()
            .join(Self::RECORDS)
            .join(format!("{id}.json"));
        let text = std::fs::read_to_string(path).ok()?;
        let value: Value = serde_json::from_str(&text).ok()?;
        value["state"].as_str().map(str::to_owned)
    }

    async fn wait_until_done(&self, id: &str) {
        let end = tokio::time::Instant::now() + Self::STATE_DEADLINE;
        while tokio::time::Instant::now() < end && self.state(id).as_deref() != Some("done") {
            tokio::time::sleep(Self::POLL).await;
        }
        assert_eq!(self.state(id).as_deref(), Some("done"), "job {id}");
    }

    fn saved_hosts(&self) -> String {
        std::fs::read_to_string(self.root.path().join(Self::LIST_FILE)).unwrap_or_default()
    }
}

struct JobWorker {
    extension: &'static str,
    programs: &'static [(&'static str, &'static str)],
    files: &'static [(&'static str, &'static str)],
}

impl JobWorker {
    const CONTROLLER: &'static str = "ts";
    const SHARED_WORKER: &'static str = "server/workers/mirror.ts";
    const ALL: [Self; 1] = [Self {
        extension: "go",
        programs: &[("go", "version")],
        files: &[
            (
                "server/models/Mirror.go",
                "type Mirror struct {\n\tName string `json:\"name\"`\n}\n",
            ),
            (
                "server/workers/mirror.go",
                "import \"errors\"\n\n// @Job({\"mostseconds\":60})\ntype Handler struct{}\n\nfunc (Handler) POST(mirror Mirror) (Mirror, error) {\n\tif mirror.Name != \"photos\" {\n\t\treturn mirror, errors.New(\"the job input did not arrive\")\n\t}\n\treturn mirror, nil\n}\n",
            ),
        ],
    }];

    fn named(extension: &str) -> &'static Self {
        Self::ALL
            .iter()
            .find(|worker| worker.extension == extension)
            .unwrap_or_else(|| panic!("no job worker uses .{extension}"))
    }

    fn available(&self) -> bool {
        let found = self.programs.iter().all(|(program, flag)| {
            Toolchain::checked(program, ProgramProbe::answers(program, flag))
        });
        if !found {
            eprintln!(
                "skipping {} job workers: missing one of {:?}",
                self.extension, self.programs
            );
        }
        found
    }

    fn place(&self, project: &JobLanguageProject) {
        std::fs::remove_file(project.root.path().join(Self::SHARED_WORKER)).expect("worker");
        for (relative, source) in self.files {
            project.write(relative, source);
        }
    }
}

async fn a_worker_runs_its_job_in(extension: &str) {
    let worker = JobWorker::named(extension);
    let language = JobLanguage::named(JobWorker::CONTROLLER);
    if !worker.available() || !language.available() {
        return;
    }
    let project = JobLanguageProject::create(language);
    worker.place(&project);
    starts_lists_and_changes_hosts(&project, extension).await;
}

async fn starts_lists_and_changes_hosts_in(extension: &str) {
    let language = JobLanguage::named(extension);
    if !language.available() {
        return;
    }
    let project = JobLanguageProject::create(language);
    starts_lists_and_changes_hosts(&project, extension).await;
}

async fn starts_lists_and_changes_hosts(project: &JobLanguageProject, extension: &str) {
    let server = project
        .bind()
        .await
        .unwrap_or_else(|failure| panic!("{extension}: {failure}"));
    let port = server.address().port();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let running = tokio::spawn(server.run_until(async {
        let _ = stopped.await;
    }));
    let started =
        JobLanguageProject::send(port, "POST", "/mirrors", JobLanguageProject::INPUT).await;
    let started = JobLanguageProject::json_body(&started, "HTTP/1.1 202");
    let id = started["id"].as_str().expect("job id").to_owned();
    assert_eq!(started["job"], "mirror", "{extension}: {started}");
    project.wait_until_done(&id).await;
    let listed = JobLanguageProject::send(port, "GET", "/mirrors", "").await;
    let listed = JobLanguageProject::json_body(&listed, "HTTP/1.1 200");
    let runs = listed.as_array().expect("job list");
    assert!(
        runs.iter()
            .any(|run| run["id"] == id.as_str() && run["state"] == "done"),
        "{extension}: {listed}"
    );
    let changed =
        JobLanguageProject::send(port, "POST", "/mirrors/hosts", JobLanguageProject::HOSTS).await;
    let changed = JobLanguageProject::json_body(&changed, "HTTP/1.1 200");
    assert_eq!(
        changed[0]["host"],
        JobLanguageProject::HOST,
        "{extension}: {changed}"
    );
    assert!(
        project.saved_hosts().contains(JobLanguageProject::HOST),
        "{extension}: {}",
        project.saved_hosts()
    );
    let _ = stop.send(());
    let _ = running.await;
}

struct ThrownRefusal {
    extension: &'static str,
    returned: &'static str,
    thrown: &'static str,
}

impl ThrownRefusal {
    const SECRET: &'static str = "PRIVATE_ERROR_SENTINEL";
    const REFUSED_INPUT: &'static str = "{\"name\":\"refused\"}";
    const MARKERS: [&'static str; 2] = ["StartsJob(", "starts_job("];
    const ALL: [Self; 13] = [
        Self::new(
            "java",
            "return input;",
            "if (input.name().equals(\"refused\")) {\n            throw new IllegalStateException(\"PRIVATE_ERROR_SENTINEL\");\n        }\n        return input;",
        ),
        Self::new(
            "groovy",
            "return input",
            "if (input.name() == 'refused') {\n            throw new IllegalStateException('PRIVATE_ERROR_SENTINEL')\n        }\n        return input",
        ),
        Self::new(
            "hpp",
            "return input;",
            "if (input.name == \"refused\") {\n            throw std::runtime_error(\"PRIVATE_ERROR_SENTINEL\");\n        }\n        return input;",
        ),
        Self::new(
            "cs",
            "return input;",
            "if (input.Name == \"refused\") {\n            throw new System.InvalidOperationException(\"PRIVATE_ERROR_SENTINEL\");\n        }\n        return input;",
        ),
        Self::new(
            "fs",
            "=\n        input\n",
            "=\n        if input.Name = \"refused\" then failwith \"PRIVATE_ERROR_SENTINEL\"\n        input\n",
        ),
        Self::new(
            "js",
            "return input",
            "if (input.name === 'refused') {\n      throw new Error('PRIVATE_ERROR_SENTINEL')\n    }\n    return input",
        ),
        Self::new(
            "ts",
            "return input",
            "if (input.name === 'refused') {\n      throw new Error('PRIVATE_ERROR_SENTINEL')\n    }\n    return input",
        ),
        Self::new(
            "kt",
            "return input",
            "if (input.name == \"refused\") {\n            throw IllegalStateException(\"PRIVATE_ERROR_SENTINEL\")\n        }\n        return input",
        ),
        Self::new(
            "dart",
            "return input;",
            "if (input.name == \"refused\") {\n      throw StateError(\"PRIVATE_ERROR_SENTINEL\");\n    }\n    return input;",
        ),
        Self::new(
            "php",
            "return $input;",
            "if ($input->name === \"refused\") {\n            throw new \\RuntimeException(\"PRIVATE_ERROR_SENTINEL\");\n        }\n        return $input;",
        ),
        Self::new(
            "rb",
            ")\n    input\n",
            ")\n    raise \"PRIVATE_ERROR_SENTINEL\" if input.name == \"refused\"\n    input\n",
        ),
        Self::new(
            "py",
            "return input",
            "if input.name == \"refused\":\n            raise ValueError(\"PRIVATE_ERROR_SENTINEL\")\n        return input",
        ),
        Self::new(
            "lua",
            "return input",
            "if input.name == \"refused\" then\n    error(\"PRIVATE_ERROR_SENTINEL\")\n  end\n  return input",
        ),
    ];

    const fn new(extension: &'static str, returned: &'static str, thrown: &'static str) -> Self {
        Self {
            extension,
            returned,
            thrown,
        }
    }

    fn named(extension: &str) -> &'static Self {
        Self::ALL
            .iter()
            .find(|refusal| refusal.extension == extension)
            .unwrap_or_else(|| panic!("no refusal uses .{extension}"))
    }

    fn place(&self, project: &JobLanguageProject, language: &JobLanguage) {
        let (relative, source) = language
            .files
            .iter()
            .find(|(_, source)| Self::marker(source).is_some())
            .expect("a controller that starts a job");
        let (before, after) = source.split_at(Self::marker(source).expect("marker"));
        assert!(after.contains(self.returned), "{after}");
        let after = after.replacen(self.returned, self.thrown, 1);
        project.write(relative, &format!("{before}{after}"));
    }

    fn marker(source: &str) -> Option<usize> {
        Self::MARKERS.iter().find_map(|marker| source.find(marker))
    }
}

async fn a_thrown_error_starts_no_job_in(extension: &str) {
    let language = JobLanguage::named(extension);
    if !language.available() {
        return;
    }
    let project = JobLanguageProject::create(language);
    ThrownRefusal::named(extension).place(&project, language);
    let server = project
        .bind()
        .await
        .unwrap_or_else(|failure| panic!("{extension}: {failure}"));
    let port = server.address().port();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let running = tokio::spawn(server.run_until(async {
        let _ = stopped.await;
    }));
    let refused =
        JobLanguageProject::send(port, "POST", "/mirrors", ThrownRefusal::REFUSED_INPUT).await;
    assert!(!refused.contains(ThrownRefusal::SECRET), "{refused}");
    assert!(refused.starts_with("HTTP/1.1 500"), "{refused}");
    assert!(!refused.contains("\"id\""), "{refused}");
    let listed = JobLanguageProject::send(port, "GET", "/mirrors", "").await;
    let listed = JobLanguageProject::json_body(&listed, "HTTP/1.1 200");
    assert_eq!(listed, serde_json::json!([]), "{extension}");
    let started =
        JobLanguageProject::send(port, "POST", "/mirrors", JobLanguageProject::INPUT).await;
    let started = JobLanguageProject::json_body(&started, "HTTP/1.1 202");
    assert_eq!(started["job"], "mirror", "{extension}: {started}");
    let _ = stop.send(());
    let _ = running.await;
}

one_test_per_case!(
    a_handler_starts_a_job_with_a_model_lists_it_and_changes_a_host_list,
    async starts_lists_and_changes_hosts_in,
    all JobLanguage::ALL.map(|language| language.extension),
    [
        java => "java",
        groovy => "groovy",
        cpp => "hpp",
        csharp => "cs",
        fsharp => "fs",
        javascript => "js",
        typescript => "ts",
        kotlin => "kt",
        dart => "dart",
        php => "php",
        ruby => "rb",
        python => "py",
        go => "go",
        rust => "rs",
        lua => "lua",
    ]
);

one_test_per_case!(
    a_worker_in_each_language_takes_its_model_from_the_route_that_starts_it,
    async a_worker_runs_its_job_in,
    all JobWorker::ALL.map(|worker| worker.extension),
    [
        go => "go",
    ]
);

one_test_per_case!(
    a_start_route_that_throws_an_error_starts_no_job,
    async a_thrown_error_starts_no_job_in,
    all ThrownRefusal::ALL.map(|refusal| refusal.extension),
    [
        java => "java",
        groovy => "groovy",
        cpp => "hpp",
        csharp => "cs",
        fsharp => "fs",
        javascript => "js",
        typescript => "ts",
        kotlin => "kt",
        dart => "dart",
        php => "php",
        ruby => "rb",
        python => "py",
        lua => "lua",
    ]
);
