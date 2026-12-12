@Setup
@Settings({"path":"catalog"})
@WhenProfile("development")
@WhenSetting({"name":"catalog.cache.enabled","havingValue":"true","matchIfMissing":false})
class CatalogSetup {
    @Min(1)
    @Max(100)
    int pageSize = 20;
    boolean cacheEnabled = false;
    static Behaviors.Configuration configure(Behaviors.Execution execution) {
        return new Behaviors.Configuration();
    }
}
