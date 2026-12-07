#[Configuration]
#[Profile("development", "test")]
#[ConditionalOnProperty({"name":"cache.enabled","havingValue":"true","matchIfMissing":false})]
struct SelectedConfigConfiguration {}

impl SelectedConfigConfiguration {
    fn configure(execution: &BehaviorExecution) -> BehaviorResult<BehaviorConfiguration> {
        assert_eq!(execution.partition, "configured", "Inactive configuration executed");
        Ok(BehaviorConfiguration::default())
    }
}

