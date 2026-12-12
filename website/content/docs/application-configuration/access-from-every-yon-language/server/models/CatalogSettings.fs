[<Settings({"path":"catalog"})>]
type CatalogSettings() =
    [<Min(1)>]
    [<Max(100)>]
    member val pageSize : int = 20 with get, set
