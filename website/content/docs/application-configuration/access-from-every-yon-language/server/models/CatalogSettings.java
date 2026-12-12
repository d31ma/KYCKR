@Settings({"path":"catalog"})
class CatalogSettings {
    @Min(1)
    @Max(100)
    int pageSize = 20;
}
