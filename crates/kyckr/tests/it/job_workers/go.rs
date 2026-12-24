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

    async fn proves(worker: (&'static str, &'static str)) {
        JobWorker {
            extension: Self::EXTENSION,
            files: [Self::MODEL, worker],
        }
        .runs_its_job()
        .await;
    }
}

#[tokio::test]
async fn a_worker_takes_its_model_from_the_route_that_starts_it() {
    GoWorker::proves(GoWorker::TAKES_MODEL).await;
}
