-- @IdentityProvider
---@class AppIdentityProvider
AppIdentityProvider = {
  ---@type table<string, Identity>
  _SESSIONS = { ["ada-token"] = { user = "ada", roles = { "Admin" } }, ["bob-token"] = { user = "bob", roles = {} } },
}

---@param request table
---@return Identity|nil
function AppIdentityProvider:identify(request)
  return self:_find(request.headers["authorization"])
end

---@param token string|nil
---@return Identity|nil
function AppIdentityProvider:_find(token)
  return self._SESSIONS[token]
end
