#![allow(clippy::expect_used)]

use crate::job_languages::{JobLanguage, JobLanguageProject, starts_lists_and_changes_hosts};

#[path = "job_workers/cpp.rs"]
mod cpp;
#[path = "job_workers/csharp.rs"]
mod csharp;
#[path = "job_workers/dart.rs"]
mod dart;
#[path = "job_workers/fsharp.rs"]
mod fsharp;
#[path = "job_workers/go.rs"]
mod go;
#[path = "job_workers/groovy.rs"]
mod groovy;
#[path = "job_workers/java.rs"]
mod java;
#[path = "job_workers/javascript.rs"]
mod javascript;
#[path = "job_workers/kotlin.rs"]
mod kotlin;
#[path = "job_workers/lua.rs"]
mod lua;
#[path = "job_workers/php.rs"]
mod php;
#[path = "job_workers/python.rs"]
mod python;
#[path = "job_workers/ruby.rs"]
mod ruby;
#[path = "job_workers/rust.rs"]
mod rust;
#[path = "job_workers/typescript.rs"]
mod typescript;

struct JobWorker {
    extension: &'static str,
    files: [(&'static str, &'static str); 2],
}

impl JobWorker {
    const CONTROLLER: &'static str = "ts";
    const SHARED_WORKER: &'static str = "server/workers/mirror.ts";
    const EXTENSIONS: [&'static str; 15] = [
        cpp::CppWorker::EXTENSION,
        csharp::CsharpWorker::EXTENSION,
        dart::DartWorker::EXTENSION,
        fsharp::FsharpWorker::EXTENSION,
        go::GoWorker::EXTENSION,
        groovy::GroovyWorker::EXTENSION,
        java::JavaWorker::EXTENSION,
        javascript::JavascriptWorker::EXTENSION,
        kotlin::KotlinWorker::EXTENSION,
        lua::LuaWorker::EXTENSION,
        php::PhpWorker::EXTENSION,
        python::PythonWorker::EXTENSION,
        ruby::RubyWorker::EXTENSION,
        rust::RustWorker::EXTENSION,
        typescript::TypescriptWorker::EXTENSION,
    ];

    async fn runs_its_job(&self) {
        if let Some(project) = self.project() {
            starts_lists_and_changes_hosts(&project, self.extension).await;
        }
    }

    async fn runs_its_job_with(&self, service: (&'static str, &'static str)) {
        if let Some(project) = self.project() {
            let (relative, source) = service;
            project.write(relative, source);
            starts_lists_and_changes_hosts(&project, self.extension).await;
        }
    }

    fn project(&self) -> Option<JobLanguageProject> {
        let controller = JobLanguage::named(Self::CONTROLLER);
        let available = JobLanguage::named(self.extension).available() && controller.available();
        available.then(|| self.placed_beside(controller))
    }

    fn placed_beside(&self, controller: &JobLanguage) -> JobLanguageProject {
        let project = JobLanguageProject::create(controller);
        self.place(&project);
        project
    }

    fn place(&self, project: &JobLanguageProject) {
        std::fs::remove_file(project.root.path().join(Self::SHARED_WORKER)).expect("worker");
        for (relative, source) in self.files {
            project.write(relative, source);
        }
    }
}

#[test]
fn every_job_language_has_its_own_worker_file() {
    let mut tested = JobWorker::EXTENSIONS;
    let mut all = JobLanguage::ALL.map(|language| language.extension);
    tested.sort_unstable();
    all.sort_unstable();
    assert_eq!(tested, all, "every job language needs its own worker file");
}
