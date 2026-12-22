#![allow(clippy::expect_used)]

use crate::outgoing_host_trial::{HeldService, TrialProject};
use crate::outgoing_loopback::LoopbackProbe;
use std::path::Path;
use std::time::Duration;

struct HostWorker;

impl HostWorker {
    const FILE: &'static str = "server/workers/hosts.go";
    const RUNS: &'static str = "runs";
    const POLL: Duration = Duration::from_millis(50);
    const SOURCE: &'static str = r#"import (
	"io"
	"os"
	"strconv"
)

// @Schedule({"fixedDelaySeconds":1,"initialDelaySeconds":0,"changesOutgoingHosts":"__GROUP__"})
type Handler struct{}

func (Handler) POST() []Endpoint {
	runs, _ := os.OpenFile("__RUNS__", os.O_APPEND|os.O_CREATE|os.O_WRONLY, 0o600)
	runs.WriteString("run\n")
	runs.Close()
	client, err := OutgoingHosts{}.TryLocal("buckets", "127.0.0.1", __PORT__)
	if err != nil {
		panic(err)
	}
	answer, err := client.Get("http://127.0.0.1:" + strconv.Itoa(__PORT__) + "/")
	if err != nil {
		panic(err)
	}
	defer answer.Body.Close()
	io.ReadAll(answer.Body)
	__END__
}
"#;

    fn project(service: u16, group: &str, end: &str) -> tempfile::TempDir {
        let root = TrialProject::create(service);
        let runs = root.path().join(Self::RUNS);
        let source = Self::SOURCE
            .replace("__GROUP__", group)
            .replace("__RUNS__", &runs.to_string_lossy())
            .replace("__PORT__", &service.to_string())
            .replace("__END__", end);
        TrialProject::write(&root.path().join(Self::FILE), &source);
        root
    }

    async fn until_runs(root: &Path, count: usize) {
        tokio::time::timeout(TrialProject::ANSWER_DEADLINE, async {
            while Self::runs(root) < count {
                tokio::time::sleep(Self::POLL).await;
            }
        })
        .await
        .expect("the worker runs");
    }

    fn runs(root: &Path) -> usize {
        std::fs::read_to_string(root.join(Self::RUNS))
            .map(|text| text.lines().count())
            .unwrap_or_default()
    }

    async fn keeps_the_list(end: &str) {
        let service = HeldService::start().await;
        service.release();
        let root = Self::project(service.port, TrialProject::GROUP, end);
        let (port, stop) = TrialProject::run(root.path()).await;
        Self::until_runs(root.path(), 2).await;
        assert_eq!(TrialProject::saved(root.path()), None, "{end}");
        TrialProject::assert_closed(port, service.port).await;
        let _stopped = stop.send(());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_marked_worker_tries_a_host_and_puts_it_in_the_list() {
    if !LoopbackProbe::available(TrialProject::GO) {
        return;
    }
    let service = HeldService::start().await;
    service.release();
    let end = format!(
        "return []Endpoint{{{{Host: \"127.0.0.1\", Port: {}, Local: true}}}}",
        service.port
    );
    let root = HostWorker::project(service.port, TrialProject::GROUP, &end);
    let (port, stop) = TrialProject::run(root.path()).await;
    HostWorker::until_runs(root.path(), 2).await;
    let probe = TrialProject::probe(port, service.port).await;
    assert!(probe.contains("reached"), "{probe}");
    let _stopped = stop.send(());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_worker_that_fails_or_answers_nothing_or_a_refused_list_keeps_the_list() {
    if !LoopbackProbe::available(TrialProject::GO) {
        return;
    }
    HostWorker::keeps_the_list("panic(\"the worker failed\")").await;
    HostWorker::keeps_the_list("return nil").await;
    HostWorker::keeps_the_list(
        "return []Endpoint{{Host: \"169.254.169.254\", Port: 443, Local: true}}",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_worker_that_names_a_group_that_is_not_served_stops_the_start() {
    if !LoopbackProbe::available(TrialProject::GO) {
        return;
    }
    let service = HeldService::start().await;
    let root = HostWorker::project(service.port, "others", "return nil");
    let failure = TrialProject::start_failure(root.path()).await;
    assert!(failure.contains("KY2220"), "{failure}");
    assert!(failure.contains("server/workers/hosts.go"), "{failure}");
}
