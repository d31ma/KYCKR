use crate::annotation_rules::AnnotationRulesExt;
use yckr_core::annotation_rule::AnnotationRules;

pub(crate) struct FsharpMarkers;

impl FsharpMarkers {
    pub(crate) fn strip(source: &str) -> String {
        yckr_core::fsharp_markers::FsharpMarkers::strip(source, &|name| {
            AnnotationRules::find(name).is_some()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::FsharpMarkers;

    #[test]
    fn tachyon_attributes_are_blanked_and_others_stay() {
        let source = "[<TacSomething>] let x = 1 [<Other>] let y = 2";
        let stripped = FsharpMarkers::strip(source);
        assert_eq!(stripped, "[<           >] let x = 1 [<     >] let y = 2");
    }
}
