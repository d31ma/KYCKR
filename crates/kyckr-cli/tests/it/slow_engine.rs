use std::error::Error;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Command;

pub(crate) struct SlowEngine {
    folder: tempfile::TempDir,
}

impl SlowEngine {
    const WRITE_MS: u64 = 1500;
    const PROGRAM: &'static str = "byckr";
    const SOURCE_FILE: &'static str = "main.go";
    const PAUSE_MARK: &'static str = "WRITE_MS";
    const SOURCE: &'static str = r#"package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"os"
	"time"
)

type request struct {
	Op string `json:"op"`
}

func answer(op string) string {
	switch op {
	case "handshake":
		return `{"protocolVersion":1}`
	case "putData":
		time.Sleep(WRITE_MS * time.Millisecond)
		return `"saved"`
	}
	return `{}`
}

func main() {
	if os.Args[1] == "version" {
		return
	}
	lines := bufio.NewScanner(os.Stdin)
	for lines.Scan() {
		var asked request
		if json.Unmarshal(lines.Bytes(), &asked) != nil {
			os.Exit(1)
		}
		fmt.Printf("{\"ok\":true,\"result\":%s}\n", answer(asked.Op))
	}
}
"#;

    pub(crate) fn build() -> Result<Self, Box<dyn Error>> {
        let engine = Self {
            folder: tempfile::tempdir()?,
        };
        engine.compile()?;
        engine.check_that_it_starts()?;
        Ok(engine)
    }

    pub(crate) fn search_path(&self) -> Result<OsString, Box<dyn Error>> {
        let inherited = std::env::var_os("PATH").unwrap_or_default();
        let own = std::iter::once(self.folder.path().to_path_buf());
        Ok(std::env::join_paths(
            own.chain(std::env::split_paths(&inherited)),
        )?)
    }

    fn compile(&self) -> Result<(), Box<dyn Error>> {
        let source = Self::SOURCE.replace(Self::PAUSE_MARK, &Self::WRITE_MS.to_string());
        std::fs::write(self.folder.path().join(Self::SOURCE_FILE), source)?;
        let mut command = Command::new("go");
        command
            .args(["build", "-o"])
            .arg(self.program())
            .arg(Self::SOURCE_FILE)
            .current_dir(self.folder.path());
        Self::run(&mut command)
    }

    fn check_that_it_starts(&self) -> Result<(), Box<dyn Error>> {
        Self::run(Command::new(self.program()).arg("version"))
    }

    fn program(&self) -> PathBuf {
        self.folder
            .path()
            .join(Self::PROGRAM)
            .with_extension(std::env::consts::EXE_EXTENSION)
    }

    fn run(command: &mut Command) -> Result<(), Box<dyn Error>> {
        let output = command.output()?;
        assert!(output.status.success(), "{output:?}");
        Ok(())
    }
}
