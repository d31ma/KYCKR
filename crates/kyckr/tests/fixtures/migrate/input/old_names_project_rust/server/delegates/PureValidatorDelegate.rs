use crate::models::ProductInput;
#[Delegate]
struct PureValidatorDelegate {}

impl PureValidatorDelegate {
    fn check(&self, #[Check(ProductInput)] input: BehaviorValue) -> BehaviorResult<BehaviorValue> { Ok(input) }
}

