use std::path::Path;
use yckr_source::annotation_layout::CohesionCheck;

pub struct BranchRule;

impl BranchRule {
    pub fn assert_followed(project: &Path) {
        let refused: Vec<String> = CohesionCheck::migration_findings(project)
            .into_iter()
            .map(|finding| format!("{}: {}", finding.source, finding.detail))
            .collect();
        assert_eq!(refused, Vec::<String>::new(), "a fixture breaks YC1314");
    }
}
