#pragma once

struct [[Settings({"path":"catalog"})]] CatalogSettings {
    int pageSize = 20;
    bool cacheEnabled = false;
};
