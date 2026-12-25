-- @Service
---@class OrderService
OrderService = {
  -- @Needs
  ---@type OrderClient
  order_client = nil,
  ---@type integer
  status = 0,
  ---@type string
  title = "",
  ---@type integer
  mistakes = 0,
}

---@return nil
function OrderService:send()
  local _, failure = pcall(self.order_client.send, self.order_client, { name = "", level = 12 })
  self:_show(BehaviorError.status_of(failure), self:_problem_of(failure))
end

---@param failure any
---@return Problem
function OrderService:_problem_of(failure)
  return BehaviorError.body_of(failure, Problem) or { title = "", status = 0, errors = {} }
end

---@param status integer
---@param problem Problem
---@return nil
function OrderService:_show(status, problem)
  self.status = status
  self.title = problem.title
  self.mistakes = #problem.errors
end
