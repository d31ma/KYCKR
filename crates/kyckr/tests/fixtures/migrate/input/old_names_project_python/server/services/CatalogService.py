from typing import Annotated

@cache_config({"name":"catalog","ttlMs":30000,"maxBytes":65536,"maxEntries":256})
@service
class CatalogService:
    PAGE = 'page'
    CALLS = 'calls'

    @cacheable
    async def read(self, page: Annotated[object, page_defaults({"defaultSize":20,"maxSize":100,"sort":["id"]})]):
        BackendDelegate.calls += 1
        return {self.CALLS: BackendDelegate.calls, self.PAGE: page}
    @cacheable
    async def price(self, sku: Annotated[str, cache_key], note: str):
        BackendDelegate.prices += 1
        return BackendDelegate.prices
    @cache_put({"method":"read"})
    async def replace(self, value, page):
        if value == 'fail':
            raise ValueError('failed mutation')
        return {self.CALLS: value, self.PAGE: page}
    @cache_evict({"method":"read"})
    async def remove(self, page):
        return True

