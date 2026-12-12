#[Setup]
#[Settings({"path":"catalog","defaults":{"pageSize":20,"cacheEnabled":false}})]
#[WhenProfile("development")]
#[WhenSetting({"name":"catalog.cache.enabled","havingValue":"true","matchIfMissing":false})]
struct CatalogSetup {
    #[Min(1)]
    #[Max(100)]
    pageSize: i64,
    cacheEnabled: bool,
}
impl CatalogSetup {
    fn configure(_execution: &BehaviorExecution) -> BehaviorResult<BehaviorConfiguration> {
        Ok(BehaviorConfiguration::default())
    }
}
