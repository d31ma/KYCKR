use super::JobStopLanguages;

struct Go;

impl Go {
    const LANGUAGE: JobStopLanguages = JobStopLanguages {
        extension: "go",
        programs: &[("go", "version")],
        tells_its_id: r#"package main

import "net/http"

type Handler struct{}

func (Handler) POST(request *http.Request) (any, error) {
	progress := JobProgress{}
	if progress.Stopped() {
		return map[string]string{"id": "stopped"}, nil
	}
	return map[string]string{"id": progress.JobId()}, nil
}
"#,
        cleans_up: r#"package main

import (
	"net/http"
	"os"
	"time"
)

type Handler struct{}

func (Handler) POST(request *http.Request) (any, error) {
	progress := os.Getenv("KYCKR_JOB_PROGRESS")
	if failure := os.WriteFile(progress+".started", nil, 0o600); failure != nil {
		return nil, failure
	}
	for !(JobProgress{}).Stopped() {
		time.Sleep(20 * time.Millisecond)
	}
	return map[string]string{}, os.WriteFile(progress+".cleaned", nil, 0o600)
}
"#,
        fails: r#"package main

import (
	"errors"
	"net/http"
)

type Handler struct{}

func (Handler) POST(request *http.Request) (any, error) {
	return nil, errors.New("the disk is full")
}
"#,
    };
}

#[tokio::test]
async fn a_job_knows_its_id() {
    Go::LANGUAGE.a_job_knows_its_id().await;
}

#[tokio::test]
async fn there_is_no_id_outside_a_job() {
    Go::LANGUAGE.there_is_no_id_outside_a_job().await;
}

#[tokio::test]
async fn a_stopped_job_cleans_up() {
    Go::LANGUAGE.a_stopped_job_cleans_up().await;
}

#[tokio::test]
async fn a_failed_job_shows_its_error_text() {
    Go::LANGUAGE.a_failed_job_shows_its_error_text().await;
}
