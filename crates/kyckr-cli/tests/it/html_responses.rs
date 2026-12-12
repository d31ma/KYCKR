use crate::handler_project::HandlerProject;
use crate::handler_toolchain::HandlerToolchain;
use std::error::Error;

struct HtmlResponses;

impl HtmlResponses {
    const JAVASCRIPT_PATH: &'static str = "server/workers/javascript.js";
    const JAVASCRIPT: &'static str = r"
export class Handler {
  static GET() {
    return new Response('<main><h1>JavaScript HTML</h1></main>', {
      status: 203,
      headers: { 'Content-Type': 'text/html; charset=utf-8', 'X-View': 'handler' },
    })
  }
}
";
    const JAVASCRIPT_ROUTE: &'static str = "/javascript";
    const JAVASCRIPT_HTML: &'static str = "<main><h1>JavaScript HTML</h1></main>";
    const PYTHON_PATH: &'static str = "server/workers/python.py";
    const PYTHON: &'static str = r#"
from http import HTTPStatus


class Handler:
    @staticmethod
    def GET(request):
        headers = {"Content-Type": "text/html; charset=utf-8", "X-View": "handler"}
        return (HTTPStatus.NON_AUTHORITATIVE_INFORMATION, headers, "<main><h1>Python HTML</h1></main>")
"#;
    const PYTHON_ROUTE: &'static str = "/python";
    const PYTHON_HTML: &'static str = "<main><h1>Python HTML</h1></main>";
    const PYTHON_RUNTIME: &'static str = "--python-runtime";
    const NODE: &'static str = "node";
    const VERSION_FLAG: &'static str = "--version";
    const NON_AUTHORITATIVE: u16 = 203;
    const ROUTE_OPTION: &'static str = "--route";
    const METHOD_OPTION: &'static str = "--method";
    const GET: &'static str = "GET";

    fn response(
        source: &str,
        contents: &str,
        arguments: &[&str],
    ) -> Result<serde_json::Value, Box<dyn Error>> {
        let project = HandlerProject::new()?;
        project.write(source, contents)?;
        let output = project.invoke(source).args(arguments).output()?;
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(serde_json::from_slice(&output.stdout)?)
    }

    fn assert_explicit_html(response: &serde_json::Value, html: &str) {
        assert_eq!(response["status"], Self::NON_AUTHORITATIVE, "{response}");
        assert_eq!(
            response["headers"]["content-type"],
            serde_json::json!(["text/html; charset=utf-8"]),
            "{response}"
        );
        assert_eq!(
            response["headers"]["x-view"],
            serde_json::json!(["handler"]),
            "{response}"
        );
        assert_eq!(response["body"]["data"], html, "{response}");
    }
}

#[test]
fn a_javascript_handler_returns_its_own_html_response() -> Result<(), Box<dyn Error>> {
    if !HandlerToolchain::checked(HtmlResponses::NODE, HtmlResponses::VERSION_FLAG) {
        return Ok(());
    }
    let response = HtmlResponses::response(
        HtmlResponses::JAVASCRIPT_PATH,
        HtmlResponses::JAVASCRIPT,
        &[
            HtmlResponses::ROUTE_OPTION,
            HtmlResponses::JAVASCRIPT_ROUTE,
            HtmlResponses::METHOD_OPTION,
            HtmlResponses::GET,
        ],
    )?;
    HtmlResponses::assert_explicit_html(&response, HtmlResponses::JAVASCRIPT_HTML);
    Ok(())
}

#[test]
fn a_python_handler_returns_its_own_html_response() -> Result<(), Box<dyn Error>> {
    if !HandlerToolchain::checked(HandlerToolchain::PYTHON, HtmlResponses::VERSION_FLAG) {
        return Ok(());
    }
    let response = HtmlResponses::response(
        HtmlResponses::PYTHON_PATH,
        HtmlResponses::PYTHON,
        &[
            HtmlResponses::ROUTE_OPTION,
            HtmlResponses::PYTHON_ROUTE,
            HtmlResponses::METHOD_OPTION,
            HtmlResponses::GET,
            HtmlResponses::PYTHON_RUNTIME,
            HandlerToolchain::PYTHON,
        ],
    )?;
    HtmlResponses::assert_explicit_html(&response, HtmlResponses::PYTHON_HTML);
    Ok(())
}
