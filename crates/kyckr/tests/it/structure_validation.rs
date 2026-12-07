#![allow(clippy::expect_used)]

use crate::support::backend_server::BackendServer;
use std::fs;
use std::path::Path;

struct StructureCheck;

impl StructureCheck {
    const CHECKED: [u16; 5] = [1310, 1318, 1327, 1363, 1369];
    const BASE_CONTROLLER: (&'static str, &'static str) = (
        "server/controllers/HomeController.py",
        "@request_route('/home')\n@public\nclass HomeController:\n    @get_route\n    def get(self, request):\n        return (200, {}, 'home')\n",
    );

    fn write(root: &Path, name: &str, text: &str) {
        let path = root.join(name);
        fs::create_dir_all(path.parent().expect("parent")).expect("directories");
        fs::write(path, text).expect("source");
    }

    fn server_project() -> tempfile::TempDir {
        let workspace = tempfile::tempdir().expect("workspace");
        let (path, source) = Self::BASE_CONTROLLER;
        Self::write(workspace.path(), path, source);
        workspace
    }

    fn problems(root: &Path) -> Vec<(u16, String, String)> {
        BackendServer::discover(root).map_or_else(
            |failure| {
                failure
                    .diagnostics()
                    .iter()
                    .map(|found| {
                        let file = found
                            .spans
                            .first()
                            .map(|span| span.file.clone())
                            .unwrap_or_default();
                        (found.code.number(), file, found.message.clone())
                    })
                    .collect()
            },
            |_| Vec::new(),
        )
    }

    fn structure_problems(root: &Path) -> Vec<(u16, String, String)> {
        Self::problems(root)
            .into_iter()
            .filter(|(code, _, _)| Self::CHECKED.contains(code))
            .collect()
    }

    fn new_refusal((code, file, message): &(u16, String, String)) -> bool {
        let utility_scope = file.starts_with("client/shared/utils/") && *code != 1310;
        let utility_need = message.contains("is a utility, and it names");
        [*code == 1369, utility_scope, utility_need].contains(&true)
    }
}

#[test]
fn one_run_reports_every_structure_problem_in_nested_server_role_folders_and_languages() {
    let root = StructureCheck::server_project();
    let invalid = [
        (
            1363,
            "server/converters/money/MoneyThing.py",
            "class MoneyThing:\n    def _total(self) -> int:\n        return 0\n",
        ),
        (
            1363,
            "server/setups/boot/BootThing.go",
            "type BootThing struct {\n\ttotal int\n}\n",
        ),
        (
            1363,
            "server/entities/user/UserThing.kt",
            "class UserThing {\n    private val total: Int = 0\n}\n",
        ),
        (
            1363,
            "server/controllers/admin/AdminThing.cs",
            "public class AdminThing\n{\n    private int total = 0;\n}\n",
        ),
        (
            1310,
            "server/services/mail/Mail.rb",
            "#[Service]\nclass Mail\n  # @return [Integer]\n  def _total\n    0\n  end\nend\n",
        ),
        (
            1310,
            "server/delegates/format/FormatDelegate.lua",
            "-- @Delegate\nFormatterDelegate = {}\nFormatterDelegate.__index = FormatterDelegate\n\nfunction FormatterDelegate:_total()\n  return 0\nend\n",
        ),
        (
            1310,
            "server/services/pair/PairService.java",
            "@Service\npublic class PairService {\n    private int total = 0;\n}\nclass Extra {\n    private int total = 0;\n}\n",
        ),
        (
            1327,
            "server/utils/LabelUtils.ts",
            "export default class LabelUtils {\n  static label(home: HomeController): string {\n    return String(home)\n  }\n}\n",
        ),
    ];
    for (_, path, source) in invalid {
        StructureCheck::write(root.path(), path, source);
    }
    let found = StructureCheck::structure_problems(root.path());
    for (code, path, _) in invalid {
        assert!(
            found
                .iter()
                .any(|(found_code, file, _)| *found_code == code && *file == path),
            "code {code} for {path} is missing: {found:#?}"
        );
    }
}

#[test]
fn server_models_utilities_and_commands_need_no_marker() {
    let root = StructureCheck::server_project();
    for (path, source) in [
        (
            "server/models/billing/Invoice.ts",
            "export interface Invoice {\n  total: number\n}\n",
        ),
        (
            "server/utils/TimeUtils.py",
            "class TimeUtils:\n    @staticmethod\n    def seconds(value: int) -> str:\n        return str(value)\n",
        ),
        (
            "server/commands/ReportCommand.js",
            "export default class ReportCommand {\n  run() { return 1 }\n}\n",
        ),
    ] {
        StructureCheck::write(root.path(), path, source);
    }
    let found = StructureCheck::structure_problems(root.path());
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn the_new_refusals_find_nothing_in_the_test_fixtures() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let projects = fs::read_dir(&fixtures)
        .expect("fixtures")
        .map(|entry| entry.expect("fixture").path())
        .filter(|path| path.is_dir());
    for project in projects {
        let found: Vec<_> = StructureCheck::problems(&project)
            .into_iter()
            .filter(StructureCheck::new_refusal)
            .collect();
        assert!(found.is_empty(), "{}: {found:#?}", project.display());
    }
}

#[test]
fn a_go_yon_backend_for_frontend_with_nested_roles_and_native_packages_passes_unchanged() {
    let workspace = tempfile::tempdir().expect("workspace");
    let root = workspace.path();
    for (path, source) in [
        (
            "server/controllers/GoGreetingController.go",
            "// @RequestRoute(\"/api/go\")\n// @Public\ntype GoGreetingController struct {\n\tsessionService *SessionService\n}\n\n// @GetRoute\nfunc (controller *GoGreetingController) GetGreeting() string {\n\treturn controller.sessionService.Label()\n}\n",
        ),
        (
            "server/services/session/SessionService.go",
            "// @Service\ntype SessionService struct {\n\tproxyBodyDelegate *ProxyBodyDelegate\n}\n\nfunc (service *SessionService) Label() string {\n\treturn service.proxyBodyDelegate.Body(DiffUtils{}.Changed(1, 2))\n}\n",
        ),
        (
            "server/delegates/proxy/ProxyBodyDelegate.go",
            "// @Delegate\ntype ProxyBodyDelegate struct {\n}\n\nfunc (helper *ProxyBodyDelegate) Body(changed bool) string {\n\tif changed {\n\t\treturn \"changed\"\n\t}\n\treturn \"same\"\n}\n",
        ),
        (
            "server/utils/diff/DiffUtils.go",
            "type DiffUtils struct{}\n\nfunc (DiffUtils) Changed(before int, after int) bool {\n\treturn before != after\n}\n",
        ),
        (
            "server/packages/go.mod",
            "module example.com/heimdall/packages\n\ngo 1.27\n",
        ),
        (
            "server/packages/helpers/git/repository.go",
            "package git\n\ntype Repository struct{ Path string }\n\nfunc (repository *Repository) Head() string {\n\treturn repository.Path\n}\n",
        ),
        (
            "server/packages/services/diff/report_builder.go",
            "package diff\n\ntype ReportBuilder struct{}\n\ntype Report struct{ Lines int }\n\nfunc (ReportBuilder) Build() Report {\n\treturn Report{}\n}\n",
        ),
        (
            "server/models/proxy/ProxySettings.go",
            "type ProxySettings struct {\n\tHost string\n\tPort int\n}\n",
        ),
    ] {
        StructureCheck::write(root, path, source);
    }
    let found = StructureCheck::problems(root);
    assert!(found.is_empty(), "{found:#?}");
}
