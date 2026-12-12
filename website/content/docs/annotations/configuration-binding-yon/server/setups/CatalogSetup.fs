[<Setup>]
[<Settings({"path":"catalog"})>]
[<WhenProfile("development")>]
[<WhenSetting({"name":"catalog.cache.enabled","havingValue":"true","matchIfMissing":false})>]
type CatalogSetup() =
    [<Min(1)>]
    [<Max(100)>]
    member val pageSize : int = 20 with get, set

    member val cacheEnabled : bool = false with get, set

    static member configure(execution: BehaviorExecution) : BehaviorAdapters = BehaviorAdapters()
