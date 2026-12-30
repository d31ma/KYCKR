use super::JobStopLanguages;

struct Lua;

impl Lua {
    const LANGUAGE: JobStopLanguages = JobStopLanguages {
        extension: "lua",
        programs: &[("lua", "-v")],
        tells_its_id: r#"---@class Handler
Handler = {}

---@param request table
---@return table
function Handler.POST(request)
  if JobProgress.stopped() then
    return { id = "stopped" }
  end
  return { id = JobProgress.jobId() }
end
"#,
        cleans_up: r#"---@class Handler
Handler = {}

---@param path string
function Handler.make(path)
  assert(io.open(path, "w")):close()
end

---@param request table
---@return table
function Handler.POST(request)
  local progress = os.getenv("KYCKR_JOB_PROGRESS")
  Handler.make(progress .. ".started")
  while not JobProgress.stopped() do
  end
  Handler.make(progress .. ".cleaned")
  return { cleaned = true }
end
"#,
        fails: r#"---@class Handler
Handler = {}

---@param request table
---@return table
function Handler.POST(request)
  error("the disk is full")
end
"#,
    };
}

#[tokio::test]
#[ignore = "KYCKR-202: a Lua job cannot read its id yet"]
async fn a_job_knows_its_id() {
    Lua::LANGUAGE.a_job_knows_its_id().await;
}

#[tokio::test]
#[ignore = "KYCKR-202: a Lua job cannot read its id yet"]
async fn there_is_no_id_outside_a_job() {
    Lua::LANGUAGE.there_is_no_id_outside_a_job().await;
}

#[tokio::test]
#[ignore = "KYCKR-202: a Lua job does not see its stop yet"]
async fn a_stopped_job_cleans_up() {
    Lua::LANGUAGE.a_stopped_job_cleans_up().await;
}

#[tokio::test]
#[ignore = "KYCKR-202: a Lua job does not show its error text yet"]
async fn a_failed_job_shows_its_error_text() {
    Lua::LANGUAGE.a_failed_job_shows_its_error_text().await;
}
