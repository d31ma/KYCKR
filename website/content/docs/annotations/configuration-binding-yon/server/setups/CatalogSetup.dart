@Setup
@Settings({"path":"catalog"})
@WhenProfile("development")
@WhenSetting({"name":"catalog.cache.enabled","havingValue":"true","matchIfMissing":false})
class CatalogSetup {
  @Min(1)
  @Max(100)
  int pageSize = 20;
  bool cacheEnabled = false;
  static BehaviorAdapters configure(BehaviorExecution execution) {
    return BehaviorAdapters();
  }
}
