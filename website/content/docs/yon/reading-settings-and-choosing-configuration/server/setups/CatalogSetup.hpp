#pragma once

class [[Setup, WhenProfile("development"), WhenSetting({"name":"catalog.cache.enabled","havingValue":"true","matchIfMissing":false})]] CatalogSetup {
public:
    static BehaviorAdapters configure(const BehaviorExecution& execution) {
        return BehaviorAdapters();
    }
};
