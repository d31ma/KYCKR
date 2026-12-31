#![allow(clippy::expect_used)]

use super::job_progress_languages::JobProgressLanguages;
use super::{HandlerCancellation, JobProcess};
use serde_json::{Value, json};
use std::fs;
use std::time::Duration;

struct WorkerAnswerTests {
    extension: &'static str,
    model: &'static str,
    worker: &'static str,
}

impl WorkerAnswerTests {
    const PROGRAM: (&'static str, &'static str) = ("dotnet", "--version");
    const MODELS: &'static str = "server/models";
    const OPERATION: &'static str = "worker.run";
    const PLACES: usize = 16;
    const LONGEST: Duration = Duration::from_mins(2);

    const CSHARP: Self = Self {
        extension: "cs",
        model: "public record Copy(string Title, int FileCount);\n",
        worker: r#"using Models;

public static class Handler
{
    public static Copy? POST() => new Copy("night copy", 3);
}
"#,
    };
    const FSHARP: Self = Self {
        extension: "fs",
        model: "type Copy = { Title: string; FileCount: int }\n",
        worker: r#"open Models

type Handler() =
    static member POST() : Copy option = Some { Title = "night copy"; FileCount = 3 }
"#,
    };

    async fn answers(&self, operation: Option<&str>, expected: Value) {
        if !JobProgressLanguages::usable(Self::PROGRAM.0, Self::PROGRAM.1) {
            return;
        }
        assert_eq!(self.answer(operation).await, expected);
    }

    async fn answer(&self, operation: Option<&str>) -> Value {
        let root = tempfile::tempdir().expect("project");
        let models = root.path().join(Self::MODELS);
        fs::create_dir_all(&models).expect("models folder");
        fs::write(models.join(format!("Copy.{}", self.extension)), self.model).expect("model");
        let source = JobProgressLanguages::source(&root, self.extension, self.worker);
        let mut request = JobProgressLanguages::request("");
        request.operation = operation.map_or(request.operation, String::from);
        let outcome = JobProcess::new(Self::LONGEST, HandlerCancellation::default())
            .run(
                &JobProgressLanguages::supervisor(Self::PLACES),
                &source,
                &request,
            )
            .await;
        JobProgressLanguages::finished_body(&outcome)
    }

    fn as_job_input() -> Value {
        json!({ "title": "night copy", "fileCount": 3 })
    }

    fn as_web_answer() -> Value {
        json!({ "Title": "night copy", "FileCount": 3 })
    }
}

#[tokio::test]
async fn a_csharp_worker_answers_its_plain_model_with_the_names_a_job_reads() {
    WorkerAnswerTests::CSHARP
        .answers(
            Some(WorkerAnswerTests::OPERATION),
            WorkerAnswerTests::as_job_input(),
        )
        .await;
}

#[tokio::test]
async fn an_fsharp_worker_answers_its_plain_model_with_the_names_a_job_reads() {
    WorkerAnswerTests::FSHARP
        .answers(
            Some(WorkerAnswerTests::OPERATION),
            WorkerAnswerTests::as_job_input(),
        )
        .await;
}

#[tokio::test]
async fn a_csharp_web_answer_keeps_its_field_names() {
    WorkerAnswerTests::CSHARP
        .answers(None, WorkerAnswerTests::as_web_answer())
        .await;
}
