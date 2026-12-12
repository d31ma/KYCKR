@Settings({"path":"catalog"})
class CatalogSettings {
    @Min(1)
    @Max(100)
    var pageSize: Int = 20
}
