from typing import Annotated

@setup
@settings({"path":"catalog"})
@when_profile("development")
@when_setting({"name":"catalog.cache.enabled","havingValue":"true","matchIfMissing":false})
class CatalogSetup:
    pageSize: Annotated[int, min(1), max(100)] = 20
    cacheEnabled: bool = False
    @staticmethod
    def configure(execution: object) -> dict[str, object]:
        return {}
