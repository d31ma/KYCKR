use super::started_job_language::StartedJobLanguage;

pub(super) struct Cpp;

impl Cpp {
    pub(super) const LANGUAGE: StartedJobLanguage = StartedJobLanguage {
        extension: "hpp",
        program: ("clang++", "--version"),
        model: (
            "server/models/Copy.hpp",
            r"#pragma once
#include <string>

struct Copy {
    std::string title;
};
",
        ),
        worker: r#"#pragma once
#include <fstream>
#include <optional>
#include "../models/Copy.hpp"

class [[Schedule({"fixedDelaySeconds":1,"initialDelaySeconds":0})]] Handler {
public:
    [[StartsJob("copy")]]
    std::optional<Copy> POST() {
        std::ofstream("__RUNS__", std::ios::app) << "run\n";
        return __ANSWER__;
    }
};
"#,
        copy: "Copy{\"night copy\"}",
        nothing: "std::nullopt",
        job: r#"#pragma once
#include <chrono>
#include <thread>
#include "../models/Copy.hpp"

class [[Job({"mostseconds":60,"mostatonce":1,"mostwaiting":1})]] Handler {
public:
    Copy POST(Copy copied) {
        std::this_thread::sleep_for(std::chrono::seconds(__SECONDS__));
        return copied;
    }
};
"#,
        fails: r#"#pragma once
#include <stdexcept>

class [[Job({"mostseconds":60,"startwithserver":true,"restartafterseconds":1})]] Handler {
public:
    void POST() {
        throw std::runtime_error("the source is away");
    }
};
"#,
        saves_error_text: false,
    };
}
