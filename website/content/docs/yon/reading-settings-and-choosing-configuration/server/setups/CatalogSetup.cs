[Setup]
[Settings({"path":"catalog"})]
[WhenProfile("development")]
[WhenSetting({"name":"catalog.cache.enabled","havingValue":"true","matchIfMissing":false})]
public sealed class CatalogSetup {
    [Min(1)]
    [Max(100)]
    public int pageSize = 20;
    public bool cacheEnabled = false;
    public static BehaviorAdapters configure(BehaviorExecution execution) { return new BehaviorAdapters(); }
}
