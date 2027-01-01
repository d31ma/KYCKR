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

    const WAITING_CSHARP: Self = Self {
        worker: r#"using Models;

public static class Handler
{
    public static async System.Threading.Tasks.Task<Copy?> POST()
    {
        await System.Threading.Tasks.Task.Delay(20);
        return new Copy("night copy", 3);
    }
}
"#,
        ..Self::CSHARP
    };
    const WAITING_CSHARP_WITHOUT_VALUE: Self = Self {
        worker: r"public static class Handler
{
    public static async System.Threading.Tasks.Task POST()
    {
        await System.Threading.Tasks.Task.Delay(20);
    }
}
",
        ..Self::CSHARP
    };
    const VALUE_TASK_CSHARP: Self = Self {
        worker: r#"using Models;

public static class Handler
{
    public static async System.Threading.Tasks.ValueTask<Copy?> POST()
    {
        await System.Threading.Tasks.Task.Delay(20);
        return new Copy("night copy", 3);
    }
}
"#,
        ..Self::CSHARP
    };
    const VALUE_TASK_CSHARP_WITHOUT_VALUE: Self = Self {
        worker: r"public static class Handler
{
    public static async System.Threading.Tasks.ValueTask POST()
    {
        await System.Threading.Tasks.Task.Delay(20);
    }
}
",
        ..Self::CSHARP
    };
    const VALUE_TASK_FSHARP: Self = Self {
        worker: r#"open Models

type Handler() =
    static member POST() : System.Threading.Tasks.ValueTask<Copy option> =
        System.Threading.Tasks.ValueTask<Copy option>(
            task {
                do! System.Threading.Tasks.Task.Delay(20)
                return Some { Title = "night copy"; FileCount = 3 }
            }
        )
"#,
        ..Self::FSHARP
    };
    const WAITING_FSHARP: Self = Self {
        worker: r#"open Models

type Handler() =
    static member POST() : System.Threading.Tasks.Task<Copy option> =
        task {
            do! System.Threading.Tasks.Task.Delay(20)
            return Some { Title = "night copy"; FileCount = 3 }
        }
"#,
        ..Self::FSHARP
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

#[tokio::test]
async fn a_csharp_worker_that_waits_answers_the_value_of_its_task() {
    WorkerAnswerTests::WAITING_CSHARP
        .answers(
            Some(WorkerAnswerTests::OPERATION),
            WorkerAnswerTests::as_job_input(),
        )
        .await;
}

#[tokio::test]
async fn an_fsharp_worker_that_waits_answers_the_value_of_its_task() {
    WorkerAnswerTests::WAITING_FSHARP
        .answers(
            Some(WorkerAnswerTests::OPERATION),
            WorkerAnswerTests::as_job_input(),
        )
        .await;
}

#[tokio::test]
async fn a_csharp_worker_that_waits_without_a_value_answers_nothing() {
    WorkerAnswerTests::WAITING_CSHARP_WITHOUT_VALUE
        .answers(Some(WorkerAnswerTests::OPERATION), Value::Null)
        .await;
}

#[tokio::test]
async fn a_csharp_web_answer_that_waits_is_the_value_of_its_task() {
    WorkerAnswerTests::WAITING_CSHARP
        .answers(None, WorkerAnswerTests::as_web_answer())
        .await;
}

#[tokio::test]
async fn a_csharp_worker_that_returns_a_value_task_answers_its_value() {
    WorkerAnswerTests::VALUE_TASK_CSHARP
        .answers(
            Some(WorkerAnswerTests::OPERATION),
            WorkerAnswerTests::as_job_input(),
        )
        .await;
}

#[tokio::test]
async fn an_fsharp_worker_that_returns_a_value_task_answers_its_value() {
    WorkerAnswerTests::VALUE_TASK_FSHARP
        .answers(
            Some(WorkerAnswerTests::OPERATION),
            WorkerAnswerTests::as_job_input(),
        )
        .await;
}

#[tokio::test]
async fn a_csharp_worker_that_returns_a_value_task_without_a_value_answers_nothing() {
    WorkerAnswerTests::VALUE_TASK_CSHARP_WITHOUT_VALUE
        .answers(Some(WorkerAnswerTests::OPERATION), Value::Null)
        .await;
}

#[tokio::test]
async fn a_csharp_web_answer_from_a_value_task_is_its_value() {
    WorkerAnswerTests::VALUE_TASK_CSHARP
        .answers(None, WorkerAnswerTests::as_web_answer())
        .await;
}
