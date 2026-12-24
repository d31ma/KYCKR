use super::JobProgressLanguages;

struct Go;

impl Go {
    const LANGUAGE: JobProgressLanguages = JobProgressLanguages {
        extension: "go",
        programs: &[("go", "version")],
        worker: r#"package main

import (
	"io"
	"net/http"
	"strings"
)

type Handler struct{}

func (Handler) POST(request *http.Request) *http.Response {
	first := JobProgress{}.Report(3, 9, "bytes", "copying")
	second := JobProgress{}.Report(4, 9, "bytes", "copying")
	last := JobProgress{}.Report(9, 9, "bytes", "")
	answer := `{"failed":false}`
	if first != nil || second != nil || last != nil {
		answer = `{"failed":true}`
	}
	return &http.Response{StatusCode: http.StatusOK, Body: io.NopCloser(strings.NewReader(answer))}
}
"#,
    };
}

#[tokio::test]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Go::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
async fn a_report_outside_a_job_does_nothing() {
    Go::LANGUAGE.does_nothing_outside_a_job().await;
}
