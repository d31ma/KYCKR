@CacheConfig({"name":"products","ttlMs":30000,"maxBytes":65536,"maxEntries":256})
@Delegate
class CatalogDelegate {
  static _FIRST_WORKING_CALL = 3;
  calls = 0;
  prices = 0;

  @Cacheable
  async find(id) {
    this.calls++;
    return { id, calls: this.calls };
  }
  @Cacheable
  async price(@CacheKey sku, note) {
    this.prices++;
    return this.prices;
  }
  @CachePut({"method":"find"})
  async replace(id, calls) { return { id, calls }; }
  @CacheEvict({"method":"find"})
  async remove(id) { return true; }

  page(@PageDefaults({"defaultSize":20,"maxSize":100,"sort":["id"]}) input) { return input; }

  @Retryable({"maxRetries":3,"delayMs":0,"multiplier":1,"maxDelayMs":50,"jitterMs":0})
  @ConcurrencyLimit({"limit":2,"policy":"block"})
  @Transactional({"adapter":"catalog"})
  async flaky() {
    this.calls++;
    if (this.calls < CatalogDelegate._FIRST_WORKING_CALL) throw Error('transient');
    return this.calls;
  }
}

