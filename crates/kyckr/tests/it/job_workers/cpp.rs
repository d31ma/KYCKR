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
#[ignore = "KYCKR-54: a C++ job does not get its input as its model yet"]
async fn a_worker_takes_its_model_from_the_route_that_starts_it() {
    CppWorker::proves(CppWorker::TAKES_MODEL).await;
}
