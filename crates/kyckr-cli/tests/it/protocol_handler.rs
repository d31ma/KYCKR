use crate::handler_project::{HandlerProject, HandlerResult};
use crate::handler_toolchain::HandlerToolchain;
use std::error::Error;
use std::process::Output;

pub(crate) struct ProtocolHandler {
    pub(crate) language: &'static str,
    pub(crate) source: &'static str,
    route: &'static str,
    runtime_arguments: &'static [&'static str],
    handler: &'static str,
}

impl ProtocolHandler {
    const PROJECT_FOLDER: &'static str = "Phase 2 🌍 project";
    const REQUEST_ID: &'static str = "binary_contract";
    const HEADER: &'static str = "x-phase=two";
    const BODY: &'static str = "héllø";
    const METHOD: &'static str = "POST";
    pub(crate) const RUBY_PROGRAM: &'static str = "ruby";
    const JAVASCRIPT: Self = Self {
        language: "javascript",
        source: "server/workers/javascript.js",
        route: "/javascript",
        runtime_arguments: &[],
        handler: r"
export class Handler {
  static async POST(request) {
    return {
      route: new URL(request.url).pathname,
      method: request.method,
      header: request.headers.get('x-phase'),
      body: await request.text(),
      language: 'javascript',
    }
  }
}
",
    };
    const PYTHON: Self = Self {
        language: "python",
        source: "server/workers/python.py",
        route: "/python",
        runtime_arguments: &["--python-runtime", HandlerToolchain::PYTHON],
        handler: r#"
import urllib.parse


class Handler:
    @staticmethod
    async def POST(request):
        return {
            "route": urllib.parse.urlsplit(request.full_url).path,
            "method": request.get_method(),
            "header": request.get_header("X-phase"),
            "body": request.data.decode(),
            "language": "python",
        }
"#,
    };
    pub(crate) const RUBY: Self = Self {
        language: "ruby",
        source: "server/workers/ruby.rb",
        route: "/ruby",
        runtime_arguments: &["--ruby-runtime", Self::RUBY_PROGRAM],
        handler: r#"
class Handler
  def self.POST(request)
    {
      "route" => request.path,
      "method" => request.method,
      "header" => request["x-phase"],
      "body" => request.body,
      "language" => "ruby"
    }
  end
end
"#,
    };
    pub(crate) const INTERPRETED: [Self; 2] = [Self::JAVASCRIPT, Self::PYTHON];

    pub(crate) fn named(language: &str) -> &'static Self {
        Self::INTERPRETED
            .iter()
            .find(|handler| handler.language == language)
            .unwrap_or_else(|| panic!("no protocol handler is written in {language}"))
    }

    pub(crate) fn project(&self) -> Result<HandlerProject, Box<dyn Error>> {
        let project = HandlerProject::in_folder(Self::PROJECT_FOLDER)?;
        project.write(self.source, self.handler)?;
        Ok(project)
    }

    fn invoked(&self, project: &HandlerProject) -> Result<Output, Box<dyn Error>> {
        let mut command = project.invoke(self.source);
        command.args([
            "--route",
            self.route,
            "--method",
            Self::METHOD,
            "--request-id",
            Self::REQUEST_ID,
            "--header",
            Self::HEADER,
            "--body",
            Self::BODY,
        ]);
        command.args(self.runtime_arguments);
        HandlerProject::output(&mut command)
    }

    pub(crate) fn assert_answers(&self) -> HandlerResult {
        let project = self.project()?;
        let output = self.invoked(&project)?;
        let response = HandlerProject::response(&output)?;
        assert_eq!(response["protocol_version"], 2, "{response}");
        assert_eq!(response["kind"], "response", "{response}");
        assert_eq!(response["request_id"], Self::REQUEST_ID, "{response}");
        assert_eq!(response["status"], 200, "{response}");
        let body = HandlerProject::body(&output)?;
        assert_eq!(body["route"], self.route, "{body}");
        assert_eq!(body["method"], Self::METHOD, "{body}");
        assert_eq!(body["header"], "two", "{body}");
        assert_eq!(body["body"], Self::BODY, "{body}");
        assert_eq!(body["language"], self.language, "{body}");
        Ok(())
    }
}
