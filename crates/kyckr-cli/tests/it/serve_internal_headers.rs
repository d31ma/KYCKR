use crate::handler_toolchain::HandlerToolchain;
use crate::one_test_per_case::one_test_per_case;
use crate::served_project::ProbeProject;
use std::error::Error;

struct InternalHeaderProbe;

impl InternalHeaderProbe {
    const CONTROLLER_PATH: &'static str = "server/controllers/HeadersController.js";
    const CONTROLLER: &'static str = "@RequestRoute('/headers')\n@Public\nclass HeadersController {\n  @GetRoute\n  getHeaders(request) {\n    return [...request.headers.keys()]\n  }\n}\n";
    const ROUTE: &'static str = "/headers";
    const PLAIN_HEADER: (&'static str, &'static str) = ("x-plain-header", "kept");
    const NODE: &'static str = "node";
    const VERSION_FLAG: &'static str = "--version";
    const HEADERS: [(&'static str, &'static str); 6] = [
        ("x-tachyon-shared-path", "1"),
        ("x-tachyon-header-list", "[]"),
        ("x-tachyon-framing-content-length", "5"),
        ("x-tachyon-framing-transfer-encoding", "chunked"),
        ("x-tachyon-framing-connection", "forged"),
        ("x-tachyon-framing-keep-alive", "forged"),
    ];

    fn names_seen_by_the_handler(
        header: (&str, &str),
    ) -> Result<(String, Vec<String>), Box<dyn Error>> {
        let project = ProbeProject::server_only(&[(Self::CONTROLLER_PATH, Self::CONTROLLER)])?;
        let (_backend, port) = project.ready(&[])?;
        let answer = project.get(port, Self::ROUTE, &[header, Self::PLAIN_HEADER])?;
        let (status, body) = ProbeProject::status_and_body(&answer)?;
        let seen: Vec<String> = serde_json::from_str(&body)?;
        Ok((status, seen))
    }

    fn assert_removed(header: (&str, &str)) -> Result<(), Box<dyn Error>> {
        if !HandlerToolchain::checked(Self::NODE, Self::VERSION_FLAG) {
            return Ok(());
        }
        let (name, _value) = header;
        let (status, seen) = Self::names_seen_by_the_handler(header)?;
        assert_eq!(status, ProbeProject::OK, "{seen:?}");
        assert!(
            !seen.iter().any(|seen| seen == name),
            "{name} reached the handler: {seen:?}"
        );
        assert!(
            seen.iter().any(|seen| seen == Self::PLAIN_HEADER.0),
            "the plain header did not reach the handler: {seen:?}"
        );
        Ok(())
    }
}

fn never_reaches_the_handler(header: (&'static str, &'static str)) {
    InternalHeaderProbe::assert_removed(header)
        .unwrap_or_else(|error| panic!("{}: {error}", header.0));
}

one_test_per_case!(
    a_client_sent_internal_header_never_reaches_the_handler,
    never_reaches_the_handler,
    all InternalHeaderProbe::HEADERS,
    [
        shared_path => ("x-tachyon-shared-path", "1"),
        header_list => ("x-tachyon-header-list", "[]"),
        framing_content_length => ("x-tachyon-framing-content-length", "5"),
        framing_transfer_encoding => ("x-tachyon-framing-transfer-encoding", "chunked"),
        framing_connection => ("x-tachyon-framing-connection", "forged"),
        framing_keep_alive => ("x-tachyon-framing-keep-alive", "forged"),
    ]
);
