#![allow(clippy::expect_used)]

use crate::support::one_test_per_case::one_test_per_case;
use crate::support::program_probe::ProgramProbe;
use kyckr::{HandlerCancellation, HandlerSource, HandlerSupervisor, HandlerSupervisorOptions};
use yckr_contracts::{HandlerRequest, HttpMethod};

struct MarkedUnit {
    extension: &'static str,
    program: &'static str,
    flag: &'static str,
    files: [(&'static str, &'static str); 5],
}

impl MarkedUnit {
    const ALL: [Self; 3] = [
        Self {
            extension: "java",
            program: "javac",
            flag: "-version",
            files: [
                (
                    "server/models/PetInput.java",
                    "record PetInput(String name) {}\n",
                ),
                (
                    "server/services/PetsService.java",
                    "@Service\nclass PetsService {\n    int count() { return 4; }\n}\n",
                ),
                (
                    "server/controllers/PetsController.java",
                    "import models.PetInput;\n\n@RequestRoute(\"/pets\")\n@Public\nclass PetsController {\n    @PutRoute(\"/{id}\")\n    long putPet(@FromPath long id, @FromBody PetInput pet, @FromQuery(\"note\") String note) {\n        return id;\n    }\n}\n",
                ),
                (
                    "server/tests/PetsTestSetup.java",
                    "@TestSetup\nclass PetsTestSetup {\n    static Behaviors.Configuration configure(Behaviors.Execution execution) {\n        return new Behaviors.Configuration(java.util.Map.of(), java.util.Map.of(), java.util.Map.of(), null, null);\n    }\n}\n",
                ),
                (
                    "server/tests/PetsServiceTest.java",
                    "@Test(PetsTestSetup.class)\nclass PetsServiceTest {\n    void testCounts() {\n        Assert.equals(4, new PetsService().count());\n    }\n}\n",
                ),
            ],
        },
        Self {
            extension: "groovy",
            program: "groovyc",
            flag: "--version",
            files: [
                (
                    "server/models/PetInput.groovy",
                    "class PetInput {\n    String name\n}\n",
                ),
                (
                    "server/services/PetsService.groovy",
                    "@Service\nclass PetsService {\n    int count() { return 4 }\n}\n",
                ),
                (
                    "server/controllers/PetsController.groovy",
                    "import models.PetInput\n\n@RequestRoute(\"/pets\")\n@Public\nclass PetsController {\n    @PutRoute(\"/{id}\")\n    long putPet(@FromPath long id, @FromBody PetInput pet, @FromQuery(\"note\") String note) {\n        return id\n    }\n}\n",
                ),
                (
                    "server/tests/PetsTestSetup.groovy",
                    "@TestSetup\nclass PetsTestSetup {\n    static Behaviors.Configuration configure(Behaviors.Execution execution) {\n        return new Behaviors.Configuration([:], [:], [:], null, null)\n    }\n}\n",
                ),
                (
                    "server/tests/PetsServiceTest.groovy",
                    "@Test(PetsTestSetup.class)\nclass PetsServiceTest {\n    void testCounts() {\n        Assert.equals(4, new PetsService().count())\n    }\n}\n",
                ),
            ],
        },
        Self {
            extension: "kt",
            program: "kotlinc",
            flag: "-version",
            files: [
                (
                    "server/models/PetInput.kt",
                    "data class PetInput(val name: String)\n",
                ),
                (
                    "server/services/PetsService.kt",
                    "@Service\nclass PetsService {\n    fun count(): Int = 4\n}\n",
                ),
                (
                    "server/controllers/PetsController.kt",
                    "import models.PetInput\n\n@RequestRoute(\"/pets\")\n@Public\nclass PetsController {\n    @PutRoute(\"/{id}\")\n    fun putPet(@FromPath id: Long, @FromBody pet: PetInput, @FromQuery(\"note\") note: String): Long {\n        return id\n    }\n}\n",
                ),
                (
                    "server/tests/PetsTestSetup.kt",
                    "@TestSetup\nclass PetsTestSetup {\n    companion object {\n        fun configure(execution: Behaviors.Execution): Behaviors.Configuration = Behaviors.Configuration()\n    }\n}\n",
                ),
                (
                    "server/tests/PetsServiceTest.kt",
                    "@Test(PetsTestSetup::class)\nclass PetsServiceTest {\n    fun testCounts() {\n        Assert.equals(4, PetsService().count())\n    }\n}\n",
                ),
            ],
        },
    ];

    fn project(&self) -> tempfile::TempDir {
        let root = tempfile::tempdir().expect("project");
        for (relative, contents) in self.files {
            let path = root.path().join(relative);
            std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
            std::fs::write(path, contents).expect("file");
        }
        root
    }

    async fn report(&self) -> String {
        let root = self.project();
        let source = HandlerSource::discover(root.path(), self.files[4].0).expect("test unit");
        HandlerSupervisor::new(HandlerSupervisorOptions::default())
            .expect("supervisor")
            .invoke(
                &source,
                &HandlerRequest::route("test_unit", "/", HttpMethod::Post),
                &HandlerCancellation::default(),
            )
            .await
            .expect("the unit compiles and runs")
            .body
            .expect("a report")
            .data
    }
}

async fn runs_beside_marked_parameters_in(extension: &str) {
    let unit = MarkedUnit::ALL
        .into_iter()
        .find(|unit| unit.extension == extension)
        .expect("a known language");
    if !ProgramProbe::answers(unit.program, unit.flag) {
        eprintln!("skipping {extension}: {} is unavailable", unit.program);
        return;
    }
    let report = unit.report().await;
    assert!(report.contains("testCounts"), "{report}");
    assert!(!report.contains("\"error\""), "{report}");
}

one_test_per_case!(
    a_test_unit_runs_beside_a_controller_with_marked_parameters,
    async runs_beside_marked_parameters_in,
    all MarkedUnit::ALL.map(|unit| unit.extension),
    [
        java => "java",
        groovy => "groovy",
        kotlin => "kt",
    ]
);
