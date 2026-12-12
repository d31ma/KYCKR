@Settings({"path":"catalog"})
class CatalogSettings {
  @Min(1)
  @Max(100)
  final int pageSize;

  const CatalogSettings({this.pageSize = 20});
}
