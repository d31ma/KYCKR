@Setup
@Settings({"path":"catalog"})
@WhenProfile("development")
@WhenSetting({"name":"catalog.cache.enabled","havingValue":"true","matchIfMissing":false})
class CatalogSetup {
    @Min(1)
    @Max(100)
    var pageSize: Int = 20
    var cacheEnabled: Boolean = false
    companion object {
        fun configure(execution: Behaviors.Execution): Behaviors.Configuration = Behaviors.Configuration()
    }
}
