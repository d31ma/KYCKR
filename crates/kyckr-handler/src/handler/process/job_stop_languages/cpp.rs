use super::JobStopLanguages;

struct Cpp;

impl Cpp {
    const LANGUAGE: JobStopLanguages = JobStopLanguages {
        extension: "hpp",
        programs: &[("clang++", "--version")],
        tells_its_id: r#"#pragma once
#include <map>
#include <string>

class [[Job({"mostseconds":60})]] Handler {
public:
    std::map<std::string, std::string> POST() {
        return {{"id", JobProgress::stopped() ? std::string("stopped") : JobProgress::jobId()}};
    }
};
"#,
        cleans_up: r#"#pragma once
#include <chrono>
#include <cstdlib>
#include <fstream>
#include <map>
#include <string>
#include <thread>

class [[Job({"mostseconds":60})]] Handler {
public:
    std::map<std::string, bool> POST() {
        const std::string progress = std::getenv("KYCKR_JOB_PROGRESS");
        std::ofstream(progress + ".started").flush();
        while (!JobProgress::stopped()) {
            std::this_thread::sleep_for(std::chrono::milliseconds(20));
        }
        std::ofstream(progress + ".cleaned").flush();
        return {{"cleaned", true}};
    }
};
"#,
        fails: r#"#pragma once
#include <map>
#include <stdexcept>
#include <string>

class [[Job({"mostseconds":60})]] Handler {
public:
    std::map<std::string, bool> POST() {
        throw std::runtime_error("the disk is full");
    }
};
"#,
    };
}

#[tokio::test]
#[ignore = "KYCKR-207: a C++ job cannot read its id yet"]
async fn a_job_knows_its_id() {
    Cpp::LANGUAGE.a_job_knows_its_id().await;
}

#[tokio::test]
#[ignore = "KYCKR-207: a C++ job cannot read its id yet"]
async fn there_is_no_id_outside_a_job() {
    Cpp::LANGUAGE.there_is_no_id_outside_a_job().await;
}

#[tokio::test]
#[ignore = "KYCKR-207: a C++ job does not see its stop yet"]
async fn a_stopped_job_cleans_up() {
    Cpp::LANGUAGE.a_stopped_job_cleans_up().await;
}

#[tokio::test]
#[ignore = "KYCKR-207: a C++ job does not show its error text yet"]
async fn a_failed_job_shows_its_error_text() {
    Cpp::LANGUAGE.a_failed_job_shows_its_error_text().await;
}
