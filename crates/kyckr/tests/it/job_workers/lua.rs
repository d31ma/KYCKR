use super::JobWorker;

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
#[ignore = "KYCKR-54: a Lua job does not get its input as its model yet"]
async fn a_worker_takes_its_model_from_the_route_that_starts_it() {
    LuaWorker::proves(LuaWorker::TAKES_MODEL).await;
}

#[tokio::test]
#[ignore = "KYCKR-54: a Lua job does not get the request and its model yet"]
async fn a_worker_takes_the_request_and_then_its_model() {
    LuaWorker::proves(LuaWorker::TAKES_REQUEST_AND_MODEL).await;
}
