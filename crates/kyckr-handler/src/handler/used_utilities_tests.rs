#![allow(clippy::expect_used)]

use std::fs;
use std::path::Path;

struct UsedUtilitiesProgram {
    folder: tempfile::TempDir,
}

impl UsedUtilitiesProgram {
    const GO_USED: (&'static str, &'static str) = (
        "server/utils/PriceUtils.go",
        "type PriceUtils struct{}\n\nfunc (PriceUtils) Label(cents int) string {\n\treturn \"price\"\n}\n",
    );
    const GO_UNUSED: (&'static str, &'static str) = (
        "server/utils/ColorUtils.go",
        "type ColorUtils struct{}\n\nfunc (ColorUtils) Name(code int) string {\n\treturn \"color\"\n}\n",
    );
    const GO_CONTROLLER: (&'static str, &'static str) = (
        "server/controllers/ShopController.go",
        "// @RequestRoute(\"/api/shop\")\n// @Public\ntype ShopController struct {\n}\n\n// @GetRoute\nfunc (controller *ShopController) GetPrice() string {\n\t// ColorUtils is only named in this comment.\n\treturn PriceUtils{}.Label(100) + \"ColorUtils\"\n}\n",
    );
    const PYTHON_USED: (&'static str, &'static str) = (
        "server/utils/PriceUtils.py",
        "class PriceUtils:\n    @staticmethod\n    def label(cents):\n        return \"price\"\n",
    );
    const PYTHON_UNUSED: (&'static str, &'static str) = (
        "server/utils/ColorUtils.py",
        "class ColorUtils:\n    @staticmethod\n    def name(code):\n        return \"color\"\n",
    );
    const PYTHON_CONTROLLER: (&'static str, &'static str) = (
        "server/controllers/ShopController.py",
        "@request_route(\"/api/shop\")\n@public\nclass ShopController:\n    # ColorUtils is only named in this comment.\n    @get_route\n    def get_price(self) -> str:\n        return PriceUtils.label(100) + \"ColorUtils\"\n",
    );

    fn new(files: [(&str, &str); 3]) -> Self {
        let folder = tempfile::tempdir().expect("project");
        for (path, source) in files {
            let target = folder.path().join(path);
            fs::create_dir_all(target.parent().expect("parent")).expect("folders");
            fs::write(target, source).expect("file");
        }
        Self { folder }
    }

    fn composed(&self, entry: (&str, &str)) -> String {
        crate::annotation_modules::assemble(self.folder.path(), Path::new(entry.0), entry.1, "yon")
            .expect("composed")
            .expect("role files")
    }

    fn composed_with_only(used: (&str, &str), entry: (&str, &str)) -> String {
        let folder = tempfile::tempdir().expect("project");
        for (path, source) in [used, entry] {
            let target = folder.path().join(path);
            fs::create_dir_all(target.parent().expect("parent")).expect("folders");
            fs::write(target, source).expect("file");
        }
        crate::annotation_modules::assemble(folder.path(), Path::new(entry.0), entry.1, "yon")
            .expect("composed")
            .expect("role files")
    }
}

#[test]
fn a_go_handler_holds_only_the_utility_it_names() {
    let program = UsedUtilitiesProgram::new([
        UsedUtilitiesProgram::GO_USED,
        UsedUtilitiesProgram::GO_UNUSED,
        UsedUtilitiesProgram::GO_CONTROLLER,
    ]);
    let composed = program.composed(UsedUtilitiesProgram::GO_CONTROLLER);
    assert!(composed.contains("type PriceUtils struct"), "{composed}");
    assert!(!composed.contains("type ColorUtils struct"), "{composed}");
    let only_used = UsedUtilitiesProgram::composed_with_only(
        UsedUtilitiesProgram::GO_USED,
        UsedUtilitiesProgram::GO_CONTROLLER,
    );
    assert_eq!(composed.len(), only_used.len(), "{composed}");
}

#[test]
fn a_python_handler_holds_only_the_utility_it_names() {
    let program = UsedUtilitiesProgram::new([
        UsedUtilitiesProgram::PYTHON_USED,
        UsedUtilitiesProgram::PYTHON_UNUSED,
        UsedUtilitiesProgram::PYTHON_CONTROLLER,
    ]);
    let composed = program.composed(UsedUtilitiesProgram::PYTHON_CONTROLLER);
    assert!(composed.contains("class PriceUtils"), "{composed}");
    assert!(!composed.contains("class ColorUtils"), "{composed}");
}
