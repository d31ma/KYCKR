use super::JobWorker;

pub(super) struct PhpWorker;

impl PhpWorker {
    pub(super) const EXTENSION: &'static str = "php";
    const MODEL: (&'static str, &'static str) = (
        "server/models/Mirror.php",
        r"<?php
class Mirror {
    public function __construct(public string $name) {}
}
",
    );
    const TAKES_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.php",
        r#"<?php
use Models\Mirror;

#[Job({"mostseconds":60})]
final class Handler
{
    public static function POST(Mirror $mirror): array
    {
        if ($mirror->name !== 'photos') {
            throw new \RuntimeException('the job input did not arrive');
        }
        return ['name' => $mirror->name];
    }
}
"#,
    );
    const TAKES_REQUEST_AND_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.php",
        r#"<?php
use Models\Mirror;

#[Job({"mostseconds":60})]
final class Handler
{
    public static function POST(mixed $request, Mirror $mirror): array
    {
        if ($mirror->name !== 'photos') {
            throw new \RuntimeException('the job input did not arrive');
        }
        return ['name' => $mirror->name];
    }
}
"#,
    );
    const SERVICE: (&'static str, &'static str) = (
        "server/services/MirrorNamesService.php",
        r"<?php
#[Service]
class MirrorNamesService
{
    public function expected(): string
    {
        return 'photos';
    }
}
",
    );
    const TAKES_MODEL_AND_NEEDS_A_SERVICE: (&'static str, &'static str) = (
        "server/workers/mirror.php",
        r#"<?php
use Models\Mirror;

#[Job({"mostseconds":60})]
final class Handler
{
    #[Needs]
    private MirrorNamesService $names;

    public function POST(Mirror $mirror): array
    {
        if ($mirror->name !== $this->names->expected()) {
            throw new \RuntimeException('the job input did not arrive');
        }
        return ['name' => $mirror->name];
    }
}
"#,
    );

    fn with(worker: (&'static str, &'static str)) -> JobWorker {
        JobWorker {
            extension: Self::EXTENSION,
            files: [Self::MODEL, worker],
        }
    }

    async fn proves(worker: (&'static str, &'static str)) {
        Self::with(worker).runs_its_job().await;
    }
}

#[tokio::test]
async fn a_worker_takes_its_model_from_the_route_that_starts_it() {
    PhpWorker::proves(PhpWorker::TAKES_MODEL).await;
}

#[tokio::test]
async fn a_worker_takes_the_request_and_then_its_model() {
    PhpWorker::proves(PhpWorker::TAKES_REQUEST_AND_MODEL).await;
}

#[tokio::test]
async fn a_worker_that_needs_a_service_takes_its_model() {
    PhpWorker::with(PhpWorker::TAKES_MODEL_AND_NEEDS_A_SERVICE)
        .runs_its_job_with(PhpWorker::SERVICE)
        .await;
}
