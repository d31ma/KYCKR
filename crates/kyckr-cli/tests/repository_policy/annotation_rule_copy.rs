use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use yckr_core::annotation_rule::{AnnotationRules, Rule};
use yckr_core::realm::Realm;

pub struct AnnotationRuleCopy;

impl AnnotationRuleCopy {
    const FILE: &'static str = "website/scripts/annotation-rule-table.json";
    const TABLE: &'static str = "table";

    pub fn committed(root: &Path) -> Result<Value, Box<dyn std::error::Error>> {
        let text = fs::read_to_string(root.join(Self::FILE))?;
        let copy: Value = serde_json::from_str(&text)?;
        Ok(copy[Self::TABLE].clone())
    }

    pub fn pinned() -> Value {
        let rules: Vec<Value> = AnnotationRules::rules().map(Self::rule).collect();
        json!({
            "realmLanguages": {
                "tac": Realm::Tac.languages(),
                "yon": Realm::Yon.languages(),
            },
            "browserHeld": AnnotationRules::CLIENT_STREAM,
            "rules": rules,
        })
    }

    fn rule(rule: &Rule) -> Value {
        json!({
            "name": rule.name,
            "tac": rule.tac,
            "yon": rule.yon,
            "code": rule.code,
        })
    }
}
