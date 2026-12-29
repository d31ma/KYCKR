use super::started_job_language::StartedJobLanguage;

pub(super) struct Lua;

impl Lua {
    pub(super) const LANGUAGE: StartedJobLanguage = StartedJobLanguage {
        extension: "lua",
        program: ("lua", "-v"),
        model: (
            "server/models/Copy.lua",
            r"---@class Copy
---@field title string
Copy = {}
",
        ),
        worker: r#"-- @Schedule({"fixedDelaySeconds":1,"initialDelaySeconds":0})
---@class Handler
Handler = {}

-- @StartsJob("copy")
---@return Copy|nil
function Handler.POST()
  local runs = assert(io.open("__RUNS__", "a"))
  runs:write("run\n")
  runs:close()
  return __ANSWER__
end
"#,
        copy: "{ title = \"night copy\" }",
        nothing: "nil",
        job: r#"-- @Job({"mostseconds":60,"mostatonce":1,"mostwaiting":1})
---@class Handler
Handler = {}

---@param copied Copy
---@return table
function Handler.POST(copied)
  local ends = os.time() + __SECONDS__
  while os.time() < ends do
  end
  return { title = copied.title }
end
"#,
        fails: r#"-- @Job({"mostseconds":60,"startwithserver":true,"restartafterseconds":1})
---@class Handler
Handler = {}

---@return nil
function Handler.POST()
  error("the source is away")
end
"#,
        saves_error_text: false,
    };
}
