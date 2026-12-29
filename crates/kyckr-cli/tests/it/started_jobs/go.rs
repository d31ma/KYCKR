use super::started_job_language::StartedJobLanguage;

pub(super) struct Go;

impl Go {
    pub(super) const LANGUAGE: StartedJobLanguage = StartedJobLanguage {
        extension: "go",
        program: ("go", "version"),
        model: (
            "server/models/Copy.go",
            r#"type Copy struct {
	Title string `json:"title"`
}
"#,
        ),
        worker: r#"import "os"

// @Schedule({"fixedDelaySeconds":1,"initialDelaySeconds":0})
type Handler struct{}

// @StartsJob("copy")
func (handler Handler) POST() (*Copy, error) {
	if failure := handler.count(); failure != nil {
		return nil, failure
	}
	return __ANSWER__
}

func (Handler) count() error {
	file, failure := os.OpenFile("__RUNS__", os.O_APPEND|os.O_CREATE|os.O_WRONLY, 0o600)
	if failure != nil {
		return failure
	}
	defer file.Close()
	_, failure = file.WriteString("run\n")
	return failure
}
"#,
        copy: "&Copy{Title: \"night copy\"}, nil",
        nothing: "nil, nil",
        job: r#"import "time"

// @Job({"mostseconds":60,"mostatonce":1,"mostwaiting":1})
type Handler struct{}

func (Handler) POST(copied Copy) (Copy, error) {
	time.Sleep(__SECONDS__ * time.Second)
	return copied, nil
}
"#,
        fails: r#"import "errors"

// @Job({"mostseconds":60,"startwithserver":true,"restartafterseconds":1})
type Handler struct{}

func (Handler) POST() error {
	return errors.New("the source is away")
}
"#,
        saves_error_text: true,
    };
}
