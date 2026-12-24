use super::JobProgressLanguages;

struct Lua;

impl Lua {
    const LANGUAGE: JobProgressLanguages = JobProgressLanguages {
        extension: "lua",
        programs: &[("lua", "-v")],
        worker: r#"---@class Handler
Handler = {}

---@param request table
---@return table
function Handler.POST(request)
  JobProgress.report(3, 9, "bytes", "copying")
  JobProgress.report(4, 9, "bytes", "copying")
  JobProgress.report(9, 9, "bytes", "")
  return { failed = false }
end
"#,
    };

    const TWO_QUICK_REPORTS: JobProgressLanguages = JobProgressLanguages {
        extension: "lua",
        programs: &[("lua", "-v")],
        worker: r#"---@class Handler
Handler = {}

function Handler.wait_for_a_new_second()
  local second = os.time()
  while os.time() == second do
  end
end

function Handler.written()
  local file = assert(io.open(os.getenv("KYCKR_JOB_PROGRESS"), "rb"))
  local text = file:read("a")
  file:close()
  return YonJson.decode(text)
end

---@param request table
---@return table
function Handler.POST(request)
  Handler.wait_for_a_new_second()
  JobProgress.report(3.0, 9, "bytes", "copying")
  JobProgress.report(4, 9, "bytes", "copying")
  local written = Handler.written()
  JobProgress.report(9, 9, "bytes", "")
  return { failed = math.type(written.done) ~= "integer" or written.done ~= 3 or written.text ~= "copying" }
end
"#,
    };
}

#[tokio::test]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Lua::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
async fn a_report_outside_a_job_does_nothing() {
    Lua::LANGUAGE.does_nothing_outside_a_job().await;
}

#[tokio::test]
async fn a_report_soon_after_another_is_not_written() {
    Lua::TWO_QUICK_REPORTS.reports_to_the_named_file().await;
}
