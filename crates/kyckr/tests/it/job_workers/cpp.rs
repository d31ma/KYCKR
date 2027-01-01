use super::JobWorker;

pub(super) struct CppWorker;

impl CppWorker {
    pub(super) const EXTENSION: &'static str = "hpp";
    const MODEL: (&'static str, &'static str) = (
        "server/models/Mirror.hpp",
        r"#pragma once
#include <string>

struct Mirror {
    std::string name;
};
",
    );
    const TAKES_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.hpp",
        r#"#pragma once
#include <stdexcept>
#include "../models/Mirror.hpp"

class [[Job({"mostseconds":60})]] Handler {
public:
    Mirror POST(Mirror mirror) {
        if (mirror.name != "photos") {
            throw std::runtime_error("the job input did not arrive");
        }
        return mirror;
    }
};
"#,
    );
    const SERVICE: (&'static str, &'static str) = (
        "server/services/MirrorNamesService.hpp",
        r#"#pragma once
#include <string>

class [[Service]] MirrorNamesService {
public:
    std::string expected() const { return "photos"; }
};
"#,
    );
    const TAKES_MODEL_AND_NEEDS_A_SERVICE: (&'static str, &'static str) = (
        "server/workers/mirror.hpp",
        r#"#pragma once
#include <stdexcept>
#include "../models/Mirror.hpp"

class [[Job({"mostseconds":60})]] Handler {
    [[Needs]] MirrorNamesService& names;

public:
    Mirror POST(Mirror mirror) {
        if (mirror.name != names.expected()) {
            throw std::runtime_error("the job input did not arrive");
        }
        return mirror;
    }
};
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
    CppWorker::proves(CppWorker::TAKES_MODEL).await;
}

#[tokio::test]
async fn a_worker_that_needs_a_service_takes_its_model() {
    CppWorker::with(CppWorker::TAKES_MODEL_AND_NEEDS_A_SERVICE)
        .runs_its_job_with(CppWorker::SERVICE)
        .await;
}
