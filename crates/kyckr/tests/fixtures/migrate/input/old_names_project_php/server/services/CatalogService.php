<?php
#[CacheConfig({"name":"catalog","ttlMs":30000,"maxBytes":65536,"maxEntries":256})]
#[Service]
class CatalogService {
    private const PAGE = 'page';
    private const CALLS = 'calls';
    public BehaviorContext $behaviors;
    #[Cacheable]
    public function read(#[PageDefaults({"defaultSize":20,"maxSize":100,"sort":["id"]})] array $page): array {
        BackendDelegate::$calls++;
        return [self::CALLS => BackendDelegate::$calls, self::PAGE => $page];
    }
    #[Cacheable]
    public function price(#[CacheKey] string $sku, string $note): int {
        BackendDelegate::$prices++;
        return BackendDelegate::$prices;
    }
    #[CachePut({"method":"read"})]
    public function replace($value, array $page): array {
        if ($value === 'fail') throw new Exception('failed mutation');
        return [self::CALLS => $value, self::PAGE => $page];
    }
    #[CacheEvict({"method":"read"})]
    public function remove(array $page): bool {
        return true;
    }
}

