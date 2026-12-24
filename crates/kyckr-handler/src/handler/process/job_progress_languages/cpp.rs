use super::JobProgressLanguages;

struct Cpp;

impl Cpp {
    const LANGUAGE: JobProgressLanguages = JobProgressLanguages {
        extension: "hpp",
        programs: &[("clang++", "--version")],
        worker: r#"#pragma once
#include <map>
#include <string>

class [[Job({"mostseconds":60})]] Handler {
public:
    std::map<std::string, bool> POST() {
        JobProgress::report(3, 9, "bytes", "copying");
        JobProgress::report(4, 9, "bytes", "copying");
        JobProgress::report(9, 9, "bytes", "");
        return {{"failed", false}};
    }
};
"#,
    };
}

#[tokio::test]
#[ignore = "KYCKR-56: cpp has no JobProgress yet"]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Cpp::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
#[ignore = "KYCKR-56: cpp has no JobProgress yet"]
async fn a_report_outside_a_job_does_nothing() {
    Cpp::LANGUAGE.does_nothing_outside_a_job().await;
}
