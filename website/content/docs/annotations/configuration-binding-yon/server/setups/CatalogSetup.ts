@Setup
@Settings({"path":"catalog"})
@WhenProfile('development')
@WhenSetting({"name":"catalog.cache.enabled","havingValue":"true","matchIfMissing":false})
export default class CatalogSetup {
  @Min(1)
  @Max(100)
  pageSize: integer = 20;
  cacheEnabled: boolean = false;
  static configure() { return {}; }
}
