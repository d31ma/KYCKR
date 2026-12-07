[CacheConfig({"name":"products","ttlMs":30000,"maxBytes":65536,"maxEntries":256})]
[Service]
public sealed class AnnotatedCatalogService {
    public BehaviorContext behaviors;
    private int calls = 0;
    public int priceCalls = 0;
    [Cacheable]
    public async System.Threading.Tasks.Task<BehaviorJSON> list([PageDefaults({"defaultSize":20,"maxSize":100,"sort":["id"]})] BehaviorJSON page) {
        await System.Threading.Tasks.Task.CompletedTask;
        calls++;
        var offset = "offset";
        return BehaviorJSON.Object(new System.Collections.Generic.Dictionary<string, BehaviorJSON> { ["calls"] = BehaviorJSON.From(calls), [offset] = page.Get(offset) });
    }
    [Cacheable]
    public async System.Threading.Tasks.Task<BehaviorJSON> price([CacheKey] BehaviorJSON sku, BehaviorJSON note) {
        await System.Threading.Tasks.Task.CompletedTask;
        priceCalls++;
        return BehaviorJSON.From(priceCalls);
    }
    public BehaviorJSON page([PageDefaults({"defaultSize":20,"maxSize":100,"sort":["id"]})] BehaviorJSON input) { return input; }
    [CachePut({"method":"list"})]
    public async System.Threading.Tasks.Task<BehaviorJSON> update(BehaviorJSON value, BehaviorJSON page) {
        await System.Threading.Tasks.Task.CompletedTask;
        return value;
    }
    [CacheEvict({"method":"list"})]
    public async System.Threading.Tasks.Task<BehaviorJSON> remove(BehaviorJSON page) {
        await System.Threading.Tasks.Task.CompletedTask;
        return BehaviorJSON.From(null);
    }
}

