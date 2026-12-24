use super::JobWorker;
use crate::job_languages::{JobLanguage, JobLanguageProject, starts_lists_and_changes_hosts};

pub(super) struct LuaWorker;

impl LuaWorker {
    pub(super) const EXTENSION: &'static str = "lua";
    const MODEL: (&'static str, &'static str) = (
        "server/models/Mirror.lua",
        r"---@class Mirror
---@field name string
Mirror = {}
",
    );
    const TAKES_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.lua",
        r#"-- @Job({"mostseconds":60})
---@class Handler
Handler = {}

---@param mirror Mirror
---@return table
function Handler.POST(mirror)
  if mirror.name ~= "photos" then
    error("the job input did not arrive")
  end
  return { name = mirror.name }
end
"#,
    );
    const TAKES_REQUEST_AND_MODEL: (&'static str, &'static str) = (
        "server/workers/mirror.lua",
        r#"-- @Job({"mostseconds":60})
---@class Handler
Handler = {}

---@param request table
---@param mirror Mirror
---@return table
function Handler.POST(request, mirror)
  if mirror.name ~= "photos" then
    error("the job input did not arrive")
  end
  return { name = mirror.name }
end
"#,
    );
    const SERVICE: (&'static str, &'static str) = (
        "server/services/MirrorNamesService.lua",
        r#"-- @Service
---@class MirrorNamesService
MirrorNamesService = {}

---@return string
function MirrorNamesService:expected()
  return "photos"
end
"#,
    );
    const TAKES_MODEL_AND_NEEDS_A_SERVICE: (&'static str, &'static str) = (
        "server/workers/mirror.lua",
        r#"-- @Job({"mostseconds":60})
---@class Handler
Handler = {
  -- @Needs
  ---@type MirrorNamesService
  names = nil,
}

---@param mirror Mirror
---@return table
function Handler:POST(mirror)
  if mirror.name ~= self.names:expected() then
    error("the job input did not arrive")
  end
  return { name = mirror.name }
end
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

    async fn proves_with_service(worker: (&'static str, &'static str)) {
        let controller = JobLanguage::named(JobWorker::CONTROLLER);
        if !JobLanguage::named(Self::EXTENSION).available() || !controller.available() {
            return;
        }
        let project = JobLanguageProject::create(controller);
        Self::with(worker).place(&project);
        let (relative, source) = Self::SERVICE;
        project.write(relative, source);
        starts_lists_and_changes_hosts(&project, Self::EXTENSION).await;
    }
}

#[tokio::test]
async fn a_worker_takes_its_model_from_the_route_that_starts_it() {
    LuaWorker::proves(LuaWorker::TAKES_MODEL).await;
}

#[tokio::test]
async fn a_worker_takes_the_request_and_then_its_model() {
    LuaWorker::proves(LuaWorker::TAKES_REQUEST_AND_MODEL).await;
}

#[tokio::test]
#[ignore = "KYCKR-141: the generated Handler of a worker with Needs passes the request in place of the model"]
async fn a_worker_that_needs_a_service_takes_its_model() {
    LuaWorker::proves_with_service(LuaWorker::TAKES_MODEL_AND_NEEDS_A_SERVICE).await;
}
