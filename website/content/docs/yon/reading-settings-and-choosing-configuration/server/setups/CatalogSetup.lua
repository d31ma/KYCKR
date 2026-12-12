-- @Setup
-- @Settings({"path":"catalog"})
-- @WhenProfile("development")
-- @WhenSetting({"name":"catalog.cache.enabled","havingValue":"true","matchIfMissing":false})
---@class CatalogSetup
CatalogSetup = {
  -- @Min(1)
  -- @Max(100)
  ---@type integer
  page_size = 0,
  ---@type boolean
  cache_enabled = false,
}

---@param execution table
---@return table
function CatalogSetup.configure(execution)
  return {}
end
