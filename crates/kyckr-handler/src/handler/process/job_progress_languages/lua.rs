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
}

#[tokio::test]
#[ignore = "KYCKR-56: lua has no JobProgress yet"]
async fn a_job_reports_progress_to_the_file_the_server_names() {
    Lua::LANGUAGE.reports_to_the_named_file().await;
}

#[tokio::test]
#[ignore = "KYCKR-56: lua has no JobProgress yet"]
async fn a_report_outside_a_job_does_nothing() {
    Lua::LANGUAGE.does_nothing_outside_a_job().await;
}
