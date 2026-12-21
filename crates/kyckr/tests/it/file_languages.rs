#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use crate::support::one_test_per_case::one_test_per_case;
use crate::support::program_probe::ProgramProbe;
use crate::support::toolchain::Toolchain;
use kyckr::ServerKind;
use std::path::Path;
use std::time::Duration;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;

struct FileLanguage {
    extension: &'static str,
    programs: &'static [(&'static str, &'static str)],
    controller: &'static str,
}

impl FileLanguage {
    const ALL: [Self; 15] = [
        Self {
            extension: "java",
            programs: &[("java", "-version"), ("javac", "-version")],
            controller: r#"import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;

@RequestRoute("/files")
@Public
class FilesController {
    @PostRoute("/{name}")
    String postFile(@FromPath String name, @FromBodyFile String file, @FromHeader("x-target") String target) throws java.io.IOException {
        Files.move(Path.of(file), Path.of(target), StandardCopyOption.REPLACE_EXISTING);
        return "moved";
    }

    @GetRoute("/{name}")
    @FileAnswer("media")
    String getFile(@FromPath String name) {
        return name;
    }
}
"#,
        },
        Self {
            extension: "groovy",
            programs: &[("java", "-version"), ("groovyc", "--version")],
            controller: r#"import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.StandardCopyOption

@RequestRoute('/files')
@Public
class FilesController {
    @PostRoute("/{name}")
    String postFile(@FromPath String name, @FromBodyFile String file, @FromHeader('x-target') String target) {
        Files.move(Path.of(file), Path.of(target), StandardCopyOption.REPLACE_EXISTING)
        return 'moved'
    }

    @GetRoute("/{name}")
    @FileAnswer('media')
    String getFile(@FromPath String name) {
        return name
    }
}
"#,
        },
        Self {
            extension: "hpp",
            programs: &[("clang++", "--version")],
            controller: r#"#pragma once
#include <filesystem>
#include <string>

class [[RequestRoute("/files")]] [[Public]] FilesController {
public:
    [[PostRoute("/{name}")]]
    std::string postFile([[FromPath]] std::string name, [[FromBodyFile]] std::string file, [[FromHeader("x-target")]] std::string target) {
        std::filesystem::rename(file, target);
        return "moved";
    }

    [[GetRoute("/{name}")]]
    [[FileAnswer("media")]]
    std::string getFile([[FromPath]] std::string name) {
        return name;
    }
};
"#,
        },
        Self {
            extension: "cs",
            programs: &[("dotnet", "--version")],
            controller: r#"using System.IO;

[RequestRoute("/files")]
[Public]
class FilesController {
    [PostRoute("/{name}")]
    public string PostFile([FromPath] string name, [FromBodyFile] string file, [FromHeader("x-target")] string target) {
        File.Move(file, target, true);
        return "moved";
    }

    [GetRoute("/{name}")]
    [FileAnswer("media")]
    public string GetFile([FromPath] string name) {
        return name;
    }
}
"#,
        },
        Self {
            extension: "fs",
            programs: &[("dotnet", "--version")],
            controller: r#"open System.IO

[<RequestRoute("/files")>]
[<Public>]
type FilesController() =
    [<PostRoute("/{name}")>]
    member this.PostFile([<FromPath>] name: string, [<FromBodyFile>] file: string, [<FromHeader("x-target")>] target: string) : string =
        File.Move(file, target, true)
        "moved"

    [<GetRoute("/{name}")>]
    [<FileAnswer("media")>]
    member this.GetFile([<FromPath>] name: string) : string =
        name
"#,
        },
        Self {
            extension: "js",
            programs: &[("node", "--version")],
            controller: r#"@RequestRoute("/files")
@Public
export class FilesController {
  static #FILE_SYSTEM = process.getBuiltinModule('node:fs')

  /**
   * @param {string} name
   * @param {string} file
   * @param {string} target
   * @returns {string}
   */
  @PostRoute("/{name}")
  postFile(@FromPath name, @FromBodyFile file, @FromHeader("x-target") target) {
    FilesController.#FILE_SYSTEM.renameSync(file, target)
    return 'moved'
  }

  /**
   * @param {string} name
   * @returns {string}
   */
  @GetRoute("/{name}")
  @FileAnswer("media")
  getFile(@FromPath name) {
    return name
  }
}
"#,
        },
        Self {
            extension: "ts",
            programs: &[("node", "--version")],
            controller: r#"import { renameSync } from 'node:fs'

@RequestRoute("/files")
@Public
export class FilesController {
  @PostRoute("/{name}")
  postFile(@FromPath name: string, @FromBodyFile file: string, @FromHeader("x-target") target: string): string {
    renameSync(file, target)
    return 'moved'
  }

  @GetRoute("/{name}")
  @FileAnswer("media")
  getFile(@FromPath name: string): string {
    return name
  }
}
"#,
        },
        Self {
            extension: "kt",
            programs: &[("java", "-version"), ("kotlinc", "-version")],
            controller: r#"import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.StandardCopyOption

@RequestRoute("/files")
@Public
class FilesController {
    @PostRoute("/{name}")
    fun postFile(@FromPath name: String, @FromBodyFile file: String, @FromHeader("x-target") target: String): String {
        Files.move(Path.of(file), Path.of(target), StandardCopyOption.REPLACE_EXISTING)
        return "moved"
    }

    @GetRoute("/{name}")
    @FileAnswer("media")
    fun getFile(@FromPath name: String): String {
        return name
    }
}
"#,
        },
        Self {
            extension: "dart",
            programs: &[("dart", "--version")],
            controller: r#"import 'dart:io';

@RequestRoute("/files")
@Public
class FilesController {
  @PostRoute("/{name}")
  String postFile(@FromPath String name, @FromBodyFile String file, @FromHeader("x-target") String target) {
    File(file).renameSync(target);
    return 'moved';
  }

  @GetRoute("/{name}")
  @FileAnswer("media")
  String getFile(@FromPath String name) {
    return name;
  }
}
"#,
        },
        Self {
            extension: "php",
            programs: &[("php-cgi", "--version")],
            controller: r#"<?php
#[RequestRoute("/files")]
#[Public]
class FilesController {
    #[PostRoute("/{name}")]
    public function postFile(#[FromPath] string $name, #[FromBodyFile] string $file, #[FromHeader("x-target")] string $target): string {
        rename($file, $target);
        return 'moved';
    }

    #[GetRoute("/{name}")]
    #[FileAnswer("media")]
    public function getFile(#[FromPath] string $name): string {
        return $name;
    }
}
"#,
        },
        Self {
            extension: "rb",
            programs: &[("ruby", "--version")],
            controller: r#"#[RequestRoute("/files")]
#[Public]
class FilesController
  # @param name [String]
  # @param file [String]
  # @param target [String]
  # @return [String]
  #[PostRoute("/{name}")]
  def post_file(
    #[FromPath]
    name,
    #[FromBodyFile]
    file,
    #[FromHeader("x-target")]
    target
  )
    File.rename(file, target)
    "moved"
  end

  # @param name [String]
  # @return [String]
  #[GetRoute("/{name}")]
  #[FileAnswer("media")]
  def get_file(
    #[FromPath]
    name
  )
    name
  end
end
"#,
        },
        Self {
            extension: "py",
            programs: &[("python3", "--version")],
            controller: r#"import os
from typing import Annotated


@request_route("/files")
@public
class FilesController:
    @post_route("/{name}")
    def post_file(self, name: Annotated[str, from_path], file: Annotated[str, from_body_file], target: Annotated[str, from_header("x-target")]) -> str:
        os.replace(file, target)
        return "moved"

    @get_route("/{name}")
    @file_answer("media")
    def get_file(self, name: Annotated[str, from_path]) -> str:
        return name
"#,
        },
        Self {
            extension: "go",
            programs: &[("go", "version")],
            controller: r#"import (
	"os"
)

// @RequestRoute("/files")
// @Public
type FilesController struct {
}

// @PostRoute("/{name}")
func (controller *FilesController) PostFile(
// @FromPath
 name string,
// @FromBodyFile
 file string,
// @FromHeader("x-target")
 target string) string {
	return controller.answer(os.Rename(file, target))
}

func (controller *FilesController) answer(failure error) string {
	if failure != nil {
		return "not moved"
	}
	return "moved"
}

// @GetRoute("/{name}")
// @FileAnswer("media")
func (controller *FilesController) GetFile(
// @FromPath
 name string) string {
	return name
}
"#,
        },
        Self {
            extension: "rs",
            programs: &[("cargo", "--version"), ("rustc", "--version")],
            controller: r#"#[RequestRoute("/files")]
#[Public]
struct FilesController {}
impl FilesController {
    fn new() -> Self { Self {} }

    #[PostRoute("/{name}")]
    fn post_file(&self, #[FromPath] name: String, #[FromBodyFile] file: String, #[FromHeader("x-target")] target: String) -> String {
        Self::answer(std::fs::rename(&file, &target))
    }

    fn answer(result: std::io::Result<()>) -> String {
        match result {
            Ok(()) => String::from("moved"),
            Err(_) => String::from("not moved"),
        }
    }

    #[GetRoute("/{name}")]
    #[FileAnswer("media")]
    fn get_file(&self, #[FromPath] name: String) -> String {
        name
    }
}
"#,
        },
        Self {
            extension: "lua",
            programs: &[("lua", "-v")],
            controller: r#"-- @RequestRoute("/files")
-- @Public
---@class FilesController
FilesController = {}

---@param name string
---@param file string
---@param target string
---@return string
-- @PostRoute("/{name}")
function FilesController:post_file(
  -- @FromPath
  name,
  -- @FromBodyFile
  file,
  -- @FromHeader("x-target")
  target
)
  assert(os.rename(file, target))
  return "moved"
end

---@param name string
---@return string
-- @GetRoute("/{name}")
-- @FileAnswer("media")
function FilesController:get_file(
  -- @FromPath
  name
)
  return name
end
"#,
        },
    ];

    fn named(extension: &str) -> &'static Self {
        Self::ALL
            .iter()
            .find(|language| language.extension == extension)
            .unwrap_or_else(|| panic!("no file language uses .{extension}"))
    }

    fn available(&self) -> bool {
        let found = self.programs.iter().all(|(program, flag)| {
            Toolchain::checked(program, ProgramProbe::answers(program, flag))
        });
        if !found {
            eprintln!(
                "skipping {} file languages: missing one of {:?}",
                self.extension, self.programs
            );
        }
        found
    }
}

struct FileRoundTrip {
    root: tempfile::TempDir,
    uploads: tempfile::TempDir,
    media: tempfile::TempDir,
}

impl FileRoundTrip {
    const NAME: &'static str = "blob.bin";
    const BYTES: [u8; 8] = [0x00, 0xff, 0xfe, 0x80, 0xc3, 0x28, 0x41, 0x0a];
    const RANGE: &'static str = "Range: bytes=1-5\r\n";
    const RANGE_ANSWER: &'static str = "bytes 1-5/8";
    const FIRST_BYTE: usize = 1;
    const END_BYTE: usize = 6;
    const HEAD_END: &'static [u8] = b"\r\n\r\n";
    const ANSWER_DEADLINE: Duration = Duration::from_mins(5);

    fn create(language: &FileLanguage) -> Self {
        let project = Self {
            root: tempfile::tempdir().expect("project"),
            uploads: tempfile::tempdir().expect("uploads"),
            media: tempfile::tempdir().expect("media"),
        };
        let folder = project.root.path().join("server/controllers");
        std::fs::create_dir_all(&folder).expect("controllers folder");
        let file = folder.join(format!("FilesController.{}", language.extension));
        std::fs::write(file, language.controller).expect("controller");
        let application = serde_json::json!({
            "handlers": {
                "bodyfile": { "folder": project.uploads.path(), "public": true },
                "files": { "media": { "folder": project.media.path() } },
            }
        });
        std::fs::write(
            project.root.path().join("server/application.json"),
            application.to_string(),
        )
        .expect("application");
        project
    }

    fn target(&self) -> std::path::PathBuf {
        self.media.path().join(Self::NAME)
    }

    fn upload_request(&self) -> Vec<u8> {
        let head = format!(
            "POST /files/{} HTTP/1.1\r\nHost: localhost\r\nx-target: {}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            Self::NAME,
            self.target().display(),
            Self::BYTES.len()
        );
        let mut bytes = BackendServer::with_secret(&head).into_bytes();
        bytes.extend_from_slice(&Self::BYTES);
        bytes
    }

    fn range_request() -> Vec<u8> {
        let head = format!(
            "GET /files/{} HTTP/1.1\r\nHost: localhost\r\n{}Content-Length: 0\r\nConnection: close\r\n\r\n",
            Self::NAME,
            Self::RANGE
        );
        BackendServer::with_secret(&head).into_bytes()
    }

    async fn exchange(port: u16, request: &[u8]) -> Vec<u8> {
        let mut stream = TcpStream::connect(("127.0.0.1", port))
            .await
            .expect("connect");
        stream.write_all(request).await.expect("request");
        let mut answer = Vec::new();
        tokio::time::timeout(Self::ANSWER_DEADLINE, stream.read_to_end(&mut answer))
            .await
            .expect("answer within the deadline")
            .expect("read");
        answer
    }

    async fn answers(&self) -> [Vec<u8>; 2] {
        let server = BackendServer::bind(self.root.path(), ServerKind::Development)
            .await
            .expect("bind");
        let port = server.address().port();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let running = tokio::spawn(server.run_until(async {
            let _ = stopped.await;
        }));
        let upload = Self::exchange(port, &self.upload_request()).await;
        let range = Self::exchange(port, &Self::range_request()).await;
        let _ = stop.send(());
        let _ = running.await;
        [upload, range]
    }

    fn split(answer: &[u8]) -> (String, &[u8]) {
        let end = answer
            .windows(Self::HEAD_END.len())
            .position(|window| window == Self::HEAD_END)
            .expect("HTTP answer");
        let head = String::from_utf8_lossy(&answer[..end]).into_owned();
        (head, &answer[end + Self::HEAD_END.len()..])
    }

    fn header_values<'answer>(head: &'answer str, name: &str) -> Vec<&'answer str> {
        head.lines()
            .filter_map(|line| line.split_once(": "))
            .filter(|(found, _)| found.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
            .collect()
    }
}

async fn moves_and_sends_back_a_body_file_in(extension: &str) {
    let language = FileLanguage::named(extension);
    if !language.available() {
        return;
    }
    let project = FileRoundTrip::create(language);
    let [upload, range] = project.answers().await;
    let (upload_head, upload_body) = FileRoundTrip::split(&upload);
    let upload_text = String::from_utf8_lossy(&upload);
    assert!(
        upload_head.starts_with("HTTP/1.1 200"),
        "{extension}: {upload_text}"
    );
    assert_eq!(upload_body, b"\"moved\"", "{extension}: {upload_text}");
    assert_eq!(
        std::fs::read(project.target()).expect("moved file"),
        FileRoundTrip::BYTES,
        "{extension}"
    );
    let (range_head, range_body) = FileRoundTrip::split(&range);
    let range_text = String::from_utf8_lossy(&range);
    assert!(
        range_head.starts_with("HTTP/1.1 206"),
        "{extension}: {range_text}"
    );
    assert_eq!(
        FileRoundTrip::header_values(&range_head, "content-range"),
        [FileRoundTrip::RANGE_ANSWER],
        "{extension}: {range_text}"
    );
    assert_eq!(
        range_body,
        &FileRoundTrip::BYTES[FileRoundTrip::FIRST_BYTE..FileRoundTrip::END_BYTE],
        "{extension}: {range_text}"
    );
}

one_test_per_case!(
    a_handler_moves_a_body_file_and_sends_it_back_with_a_range,
    async moves_and_sends_back_a_body_file_in,
    all FileLanguage::ALL.map(|language| language.extension),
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
