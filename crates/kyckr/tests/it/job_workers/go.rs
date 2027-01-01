use super::JobWorker;

pub(super) struct GoWorker;

impl GoWorker {
    pub(super) const EXTENSION: &'static str = "go";
    const MODEL: (&'static str, &'static str) = (
        "server/models/Mirror.go",
        r#"type Mirror struct {
	Name string `json:"name"`
}
"#,
    );
    const TAKES_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.go",
        r#"import "errors"

// @Job({"mostseconds":60})
type Handler struct{}

func (Handler) POST(mirror Mirror) (Mirror, error) {
	if mirror.Name != "photos" {
		return mirror, errors.New("the job input did not arrive")
	}
	return mirror, nil
}
"#,
    );
    const SERVICE: (&'static str, &'static str) = (
        "server/services/MirrorNamesService.go",
        r#"// @Service
type MirrorNamesService struct{}

func (service *MirrorNamesService) Expected() string {
	return "photos"
}
"#,
    );
    const TAKES_MODEL_AND_NEEDS_A_SERVICE: (&'static str, &'static str) = (
        "server/workers/mirror.go",
        r#"import "errors"

// @Job({"mostseconds":60})
type Handler struct {
	// @Needs
	names *MirrorNamesService
}

func (worker *Handler) POST(mirror Mirror) (Mirror, error) {
	if mirror.Name != worker.names.Expected() {
		return mirror, errors.New("the job input did not arrive")
	}
	return mirror, nil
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
    GoWorker::proves(GoWorker::TAKES_MODEL).await;
}

#[tokio::test]
async fn a_worker_that_needs_a_service_takes_its_model() {
    GoWorker::with(GoWorker::TAKES_MODEL_AND_NEEDS_A_SERVICE)
        .runs_its_job_with(GoWorker::SERVICE)
        .await;
}
