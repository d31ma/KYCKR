@Setup
@Settings({"path":"catalog"})
@WhenProfile('development')
@WhenSetting({"name":"catalog.cache.enabled","havingValue":"true","matchIfMissing":false})
export default class CatalogSetup {
  @Min(1)
  @Max(100)
  pageSize = 20;
  cacheEnabled = false;
  /** @returns {object} */
  static configure() { return {}; }
}
