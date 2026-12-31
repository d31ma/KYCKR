YonLimits = {
  MAX_FRAME_BYTES = 16 * 1024 * 1024,
  MAX_MESSAGE_CHARACTERS = 2048,
  PROTOCOL_ERROR_EXIT_CODE = 70,
  JSON_CONTENT_TYPE = "application/json; charset=utf-8",
  MISSING_METHOD = 405,
  MIDDLEWARE_PHASES = { ["middleware.before"] = "before", ["middleware.after"] = "after" },
  DELIVERY = "event.deliver",
  MISSING_LISTENERS = 404,
  PASSED = { 204, {}, {} },
  CHECK_REJECTED = 422,
  UNREADABLE_MESSAGE = "The socket message is not valid JSON, or it is nested more than %d levels deep: %s",
}

YonBase64 = {
  LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
}

function YonBase64.decode(text)
  local bits = text:gsub("[^%w%+/]", ""):gsub(".", function(letter)
    local value = YonBase64.LETTERS:find(letter, 1, true) - 1
    local binary = {}
    for shift = 5, 0, -1 do
      binary[#binary + 1] = (value >> shift) & 1
    end
    return table.concat(binary)
  end)
  return (bits:gsub("%d%d%d?%d?%d?%d?%d?%d?", function(byte)
    if #byte ~= 8 then
      return ""
    end
    return string.char(tonumber(byte, 2))
  end))
end

YonRequest = {}
YonRequest.__index = YonRequest

function YonRequest.of(frame)
  local headers = {}
  for name, values in pairs(frame.headers or {}) do
    headers[string.lower(name)] = values[1]
  end
  return setmetatable({
    method = frame.method,
    path = frame.target or frame.route or "/",
    headers = headers,
    body = YonRequest.body(frame.body),
  }, YonRequest)
end

function YonRequest.body(body)
  if body == nil then
    return ""
  end
  if body.encoding == "base64" then
    return YonBase64.decode(body.data or "")
  end
  return body.data or ""
end

function YonRequest:header(name)
  return self.headers[string.lower(name)]
end

function YonRequest:query(name)
  local query = self.path:match("%?(.*)$") or ""
  for pair in query:gmatch("[^&]+") do
    local key, value = pair:match("^([^=]*)=?(.*)$")
    if key == name then
      return value
    end
  end
  return nil
end

YonFailures = {}

function YonFailures.message(failure)
  if type(failure) == "table" then
    return tostring(failure.message or failure)
  end
  return tostring(failure)
end

function YonFailures.stop(failure)
  io.stderr:write(YonFailures.message(failure), "\n")
  io.stderr:flush()
  os.exit(1)
end

YonAnswers = {}

function YonAnswers.is_status(value)
  return math.type(value) == "integer" and value >= 100 and value <= 599
end

function YonAnswers.is_answer(value)
  return type(value) == "table" and getmetatable(value) == nil and #value == 3
    and YonAnswers.is_status(value[1]) and type(value[2]) == "table"
end

function YonAnswers.for_result(result)
  if YonAnswers.is_answer(result) then
    return YonAnswers.explicit(result)
  end
  return YonAnswers.envelope(200, { ["content-type"] = { YonLimits.JSON_CONTENT_TYPE } }, YonJson.encode(result))
end

function YonAnswers.explicit(answer)
  return YonAnswers.envelope(answer[1], YonAnswers.headers(answer[2]), YonAnswers.text(answer[3]))
end

function YonAnswers.empty(status)
  return YonAnswers.envelope(status, {}, nil)
end

function YonAnswers.envelope(status, headers, body)
  return { status = status, headers = setmetatable(headers, YonJson.OBJECT), body = body }
end

function YonAnswers.headers(raw)
  local headers = {}
  for name, value in pairs(raw) do
    if type(name) ~= "string" then
      YonJson.shape_error("Handler response header names must be strings.")
    end
    local values = type(value) == "table" and value or { value }
    for _, item in ipairs(values) do
      if type(item) ~= "string" then
        YonJson.shape_error("Handler response header '" .. name .. "' must contain strings.")
      end
    end
    headers[string.lower(name)] = values
  end
  return headers
end

function YonAnswers.text(body)
  if body == nil then
    return ""
  end
  if type(body) == "string" then
    return body
  end
  if type(body) == "table" and YonJson.is_list(body) then
    local joined = {}
    for index, part in ipairs(body) do
      if type(part) ~= "string" then
        return YonJson.encode(body)
      end
      joined[index] = part
    end
    return table.concat(joined)
  end
  return YonJson.encode(body)
end

YonErrors = {}

function YonErrors.handle(failure, candidates)
  local selected = YonErrors.nearest(failure, candidates)
  if selected == nil then
    error(failure, 0)
  end
  return YonErrors.answer(selected[2], selected[3]())
end

function YonErrors.distance(failure, error_type)
  local current = type(failure) == "table" and getmetatable(failure) or nil
  local distance = 0
  while current ~= nil do
    if current == error_type then
      return distance
    end
    local parent = getmetatable(current)
    current = parent and parent.__index or nil
    distance = distance + 1
  end
  return nil
end

function YonErrors.nearest(failure, candidates)
  local selected = nil
  local best = nil
  for _, candidate in ipairs(candidates) do
    local distance = YonErrors.distance(failure, candidate[1])
    if distance ~= nil and (best == nil or distance < best) then
      selected = candidate
      best = distance
    end
  end
  return selected
end

function YonErrors.answer(status, result)
  if YonAnswers.is_answer(result) then
    local answered = result[1] == 200 and status or result[1]
    return { answered, result[2], result[3] }
  end
  return { status, { ["content-type"] = "application/json" }, { YonJson.encode(result) } }
end

YonInput = {}

function YonInput.read()
  return YonInput.decode(YonInput.text())
end

function YonInput.decode(input)
  if #input > YonLimits.MAX_FRAME_BYTES then
    YonFailures.stop("The request exceeds the protocol frame limit.")
  end
  local ok, envelope = pcall(YonJson.decode, input)
  if not ok or type(envelope) ~= "table" then
    os.exit(YonLimits.PROTOCOL_ERROR_EXIT_CODE)
  end
  return envelope
end

function YonInput.text()
  if os.getenv("KYCKR_SOCKET_FRAMES") == "1" or YonResourceFrames.enabled() then
    return YonFrames.read() or ""
  end
  return io.stdin:read("a") or ""
end

YonResourceFrames = {
  SWITCH = "KYCKR_RESOURCE_FRAMES",
  FAILED = { error = "adapter" },
}

function YonResourceFrames.enabled()
  return os.getenv(YonResourceFrames.SWITCH) == "1"
end

function YonResourceFrames.ask(command)
  local ok, encoded = pcall(YonJson.encode, { kind = "resource", command = command })
  if not ok then
    return { error = "invalid" }
  end
  YonFrames.write(encoded)
  local raw = YonFrames.read()
  local decoded, answer = pcall(YonJson.decode, raw or "")
  if raw == nil or not decoded or type(answer) ~= "table" then
    return YonResourceFrames.FAILED
  end
  return answer
end

YonLog = {}

function YonLog.debug(message, fields)
  YonLog.write("debug", message, fields)
end

function YonLog.info(message, fields)
  YonLog.write("info", message, fields)
end

function YonLog.warn(message, fields)
  YonLog.write("warn", message, fields)
end

function YonLog.error(message, fields)
  YonLog.write("error", message, fields)
end

function YonLog.write(level, message, fields)
  local record = { event = "yon.log", level = level, message = tostring(message) }
  record.fields = setmetatable({}, YonJson.OBJECT)
  for name, value in pairs(fields or {}) do
    record.fields[name] = value
  end
  local encoded, line = pcall(YonJson.encode, record)
  if not encoded then
    record.fields = setmetatable({}, YonJson.OBJECT)
    line = YonJson.encode(record)
  end
  io.stderr:write(line, "\n")
  io.stderr:flush()
end

JobProgress = {
  FILE_VARIABLE = "KYCKR_JOB_PROGRESS",
  STOP_ENDING = ".stop",
  id = "",
  written_at = nil,
}

function JobProgress.jobId()
  return JobProgress.is_in_job() and JobProgress.id or ""
end

function JobProgress.stopped()
  if not JobProgress.is_in_job() then
    return false
  end
  local file = io.open(os.getenv(JobProgress.FILE_VARIABLE) .. JobProgress.STOP_ENDING, "rb")
  if file == nil then
    return false
  end
  file:close()
  return true
end

function JobProgress.is_in_job()
  return (os.getenv(JobProgress.FILE_VARIABLE) or "") ~= ""
end

function JobProgress.report(done, total, unit, note)
  local path = os.getenv(JobProgress.FILE_VARIABLE)
  if path == nil or (done < total and JobProgress.is_fresh()) then
    return
  end
  JobProgress.write(path, JobProgress.encoded(done, total, unit, note))
  JobProgress.written_at = os.time()
end

function JobProgress.is_fresh()
  return JobProgress.written_at == os.time()
end

function JobProgress.encoded(done, total, unit, note)
  local report = { done = math.tointeger(done) or done, total = math.tointeger(total) or total, unit = unit }
  if note ~= "" then
    report.text = note
  end
  return YonJson.encode(report)
end

function JobProgress.write(path, report)
  local next_path = path .. ".next"
  local file = assert(io.open(next_path, "wb"))
  local written, failure = file:write(report)
  local closed, close_failure = file:close()
  assert(written, failure)
  assert(closed, close_failure)
  JobProgress.replace(next_path, path)
end

function JobProgress.replace(next_path, path)
  if os.rename(next_path, path) then
    return
  end
  os.remove(path)
  assert(os.rename(next_path, path))
end

YonGatewayFrames = {}

function YonGatewayFrames.call(key, arguments)
  return YonResourceFrames.ask({ operation = "gateway", key = key, arguments = arguments })
end

YonFrames = { output = io.stdout }

function YonFrames.read()
  local prefix = io.stdin:read(#YonFrames.prefix(0))
  if prefix == nil or #prefix < #YonFrames.prefix(0) then
    return nil
  end
  local length = prefix:match("^%x+$") and tonumber(prefix, 16)
  if not length or length > YonLimits.MAX_FRAME_BYTES then
    os.exit(YonLimits.PROTOCOL_ERROR_EXIT_CODE)
  end
  if length == 0 then
    return ""
  end
  return io.stdin:read(length)
end

function YonFrames.prefix(length)
  return string.format("%08x", length)
end

function YonFrames.write(payload)
  YonFrames.output:write(YonFrames.prefix(#payload), payload)
  YonFrames.output:flush()
end

YonWarm = {
  SWITCH = "KYCKR_HANDLER_WARM",
  SOCKET_SWITCH = "KYCKR_SOCKET_FRAMES",
  SOCKET_OPEN = "socket.open",
}

function YonWarm.enabled()
  return os.getenv(YonWarm.SWITCH) == "1" and os.getenv(YonWarm.SOCKET_SWITCH) ~= "1"
end

function YonWarm.serve(program)
  YonFrames.write('{"protocol_version":2,"kind":"ready"}')
  while true do
    local request = YonInput.decode(YonWarm.read())
    if request.operation == YonWarm.SOCKET_OPEN then
      os.exit(YonLimits.PROTOCOL_ERROR_EXIT_CODE)
    end
    request.resources = nil
    YonTopics.sent = {}
    YonRunner.answer(program, request)
  end
end

function YonWarm.read()
  local width = #YonFrames.prefix(0)
  local prefix = io.stdin:read(width)
  if prefix == nil then
    os.exit(0)
  end
  local length = #prefix == width and prefix:match("^%x+$") and tonumber(prefix, 16)
  if not length or length > YonLimits.MAX_FRAME_BYTES then
    os.exit(YonLimits.PROTOCOL_ERROR_EXIT_CODE)
  end
  local payload = io.stdin:read(length) or ""
  if #payload ~= length then
    os.exit(YonLimits.PROTOCOL_ERROR_EXIT_CODE)
  end
  return payload
end

SocketPeer = {}
SocketPeer.__index = SocketPeer

function SocketPeer:send(message)
  self.session:send_to(message, self.id)
end

SocketSession = {}
SocketSession.__index = SocketSession

function SocketSession.new(id)
  return setmetatable({ id = id, inbox = {}, closed = false, sessions = nil }, SocketSession)
end

function SocketSession:send(message)
  self:send_to(message, nil)
end

function SocketSession:close()
  self.closed = true
  self:write({ kind = "close" })
end

function SocketSession:open_sessions()
  self.sessions = nil
  self:write({ kind = "sessions" })
  while self.sessions == nil and not self.closed do
    self:receive()
  end
  local peers = {}
  for index, id in ipairs(self.sessions or {}) do
    peers[index] = setmetatable({ session = self, id = tostring(id) }, SocketPeer)
  end
  return peers
end

function SocketSession:send_to(message, to)
  self:write({ kind = "event", to = to, body = { encoding = "utf8", data = YonJson.encode(message) } })
end

function SocketSession:next_message()
  while #self.inbox == 0 and not self.closed do
    self:receive()
  end
  return table.remove(self.inbox, 1)
end

function SocketSession:receive()
  local raw = YonFrames.read()
  local ok, frame = pcall(YonJson.decode, raw or "")
  if raw == nil or not ok or type(frame) ~= "table" then
    self.closed = true
    return
  end
  if frame.request_id ~= self.id then
    os.exit(YonLimits.PROTOCOL_ERROR_EXIT_CODE)
  end
  self:take(frame)
end

function SocketSession:take(frame)
  if frame.kind == "message" then
    self.inbox[#self.inbox + 1] = SocketSession.read_message((frame.body or {}).data or "null")
  elseif frame.kind == "sessions" then
    self.sessions = type(frame.sessions) == "table" and frame.sessions or {}
  else
    self.closed = true
  end
end

function SocketSession.read_message(data)
  local ok, value = pcall(YonJson.decode, data)
  if not ok then
    return { failure = string.format(YonLimits.UNREADABLE_MESSAGE, YonJson.MAX_DEPTH, YonFailures.message(value)) }
  end
  return { value = value }
end

function SocketSession:write(frame)
  frame.protocol_version = 2
  frame.request_id = self.id
  YonFrames.write(YonJson.encode(frame))
end

YonSocket = {}

function YonSocket.run(endpoint, request)
  local session = SocketSession.new(request.request_id)
  YonSocket.attempt(endpoint, session, endpoint.open, session)
  while true do
    local message = session:next_message()
    if message == nil then
      break
    elseif message.failure ~= nil then
      YonSocket.report(endpoint, session, message.failure)
    else
      YonSocket.attempt(endpoint, session, endpoint.message, session, message.value)
    end
  end
  pcall(endpoint.close, endpoint, session)
  os.exit(0)
end

function YonSocket.attempt(endpoint, session, action, ...)
  local ok, failure = pcall(action, endpoint, ...)
  if not ok then
    YonSocket.report(endpoint, session, failure)
  end
end

function YonSocket.report(endpoint, session, failure)
  io.stderr:write(YonJson.encode({ event = "handler.socket_failed", request_id = session.id, message = YonFailures.message(failure) }), "\n")
  pcall(endpoint.error, endpoint, session, failure)
end

YonTopics = { sent = {} }

function YonTopics.send(topic, payload_json)
  YonTopics.sent[#YonTopics.sent + 1] = { topic = topic, payload_json = payload_json }
end

function YonTopics.add_to(answer)
  if #YonTopics.sent > 0 and getmetatable(answer) ~= YonStream then
    answer.topics = YonTopics.sent
  end
  return answer
end

YonJobInput = { OPERATION = "worker.run" }

function YonJobInput.is_in(request)
  return request.operation == YonJobInput.OPERATION and type(request.arguments) == "table"
end

function YonJobInput.call(method, request)
  local model = YonGenerated.job_input(request.arguments[1])
  if debug.getinfo(method, "u").nparams > 1 then
    return method(YonRequest.of(request), model)
  end
  return method(model)
end

YonInvocation = {}

function YonInvocation.answer(handler, request)
  local phase = YonLimits.MIDDLEWARE_PHASES[request.operation]
  if phase ~= nil then
    return YonInvocation.middleware(handler, request, phase)
  end
  if request.operation == YonLimits.DELIVERY then
    return YonInvocation.deliver(handler, request)
  end
  local method = rawget(handler, tostring(request.method))
  if type(method) ~= "function" then
    return YonAnswers.empty(YonLimits.MISSING_METHOD)
  end
  local result = YonInvocation.call(handler, method, request)
  if getmetatable(result) == YonStream then
    return result
  end
  return YonAnswers.for_result(result)
end

function YonInvocation.call(handler, method, request)
  if rawget(handler, "KYCKR_FRAMES") then
    return method(request)
  end
  if YonJobInput.is_in(request) then
    return YonJobInput.call(method, request)
  end
  return method(YonRequest.of(request))
end

function YonInvocation.deliver(handler, request)
  local method = rawget(handler, "yon_deliver")
  if type(method) ~= "function" then
    return YonAnswers.empty(YonLimits.MISSING_LISTENERS)
  end
  method(YonJson.decode(YonRequest.body(request.body)))
  return YonAnswers.for_result(nil)
end

function YonInvocation.middleware(handler, request, phase)
  local method = rawget(handler, phase)
  if method == nil then
    return YonAnswers.for_result(YonLimits.PASSED)
  end
  local result = method(YonRequest.of(request))
  if result == nil then
    return YonAnswers.for_result(YonLimits.PASSED)
  end
  if not YonAnswers.is_answer(result) then
    YonFailures.stop("Middleware " .. phase .. "() must return a { status, headers, body } list, or nil to let the request pass.")
  end
  return YonAnswers.for_result(result)
end

YonStream = {
  MAX_FRAME_BYTES = 16 * 1024 * 1024,
  FAILED = "The handler stream failed.",
  TOO_LARGE = "Streamed event exceeds the protocol frame limit.",
}
YonStream.__index = YonStream

function YonStream.of(body)
  return setmetatable({ body = body }, YonStream)
end

function YonStream:send(output, request_id)
  local routine = coroutine.create(self.body)
  while true do
    local ok, event = coroutine.resume(routine)
    if not ok then
      io.stderr:write(YonFailures.message(event), "\n")
      YonStream.failure(output, request_id, "KY2204", YonStream.FAILED)
    end
    if coroutine.status(routine) == "dead" then
      return YonStream.finish(output, request_id)
    end
    YonStream.event(output, request_id, event)
  end
end

function YonStream.finish(output, request_id)
  if not YonWarm.enabled() then
    output:flush()
    os.exit(0)
  end
  YonStream.frame(output, YonJson.encode({ protocol_version = 2, kind = "end", request_id = request_id }))
end

function YonStream.event(output, request_id, event)
  local encoded, data = pcall(YonJson.encode, event)
  if not encoded then
    YonStream.failure(output, request_id, "KY2203", YonJson.NOT_SERIALIZABLE)
  end
  local payload = YonJson.encode({
    protocol_version = 2,
    kind = "event",
    request_id = request_id,
    body = { encoding = "utf8", data = data },
  })
  if #payload > YonStream.MAX_FRAME_BYTES then
    YonStream.failure(output, request_id, "KY2203", YonStream.TOO_LARGE)
  end
  YonStream.frame(output, payload)
end

function YonStream.failure(output, request_id, code, message)
  YonStream.frame(output, YonJson.encode({
    protocol_version = 2,
    kind = "response",
    request_id = request_id,
    status = 500,
    headers = setmetatable({}, YonJson.OBJECT),
    error = { code = code, message = message, retryable = false },
  }))
  output:flush()
  os.exit(0)
end

function YonStream.frame(output, payload)
  output:write(YonFrames.prefix(#payload), payload)
  output:flush()
end

KyckrParentWatch = {
  UNIX_SEPARATOR = "/",
  SCRIPT = [[PATH=/bin:/usr/bin; h=$PPID; v=$KYCKR_SERVER_PROCESS; s=$(ps -o ppid= -p $h 2>/dev/null | tr -d ' '); o=0; [ -n "$s" ] || pgrep -P 1 | grep -qx $h || o=1; (exec 3>&- 4>&- 5>&- 6>&- 7>&- 8>&- 9>&-; while kill -0 $h 2>/dev/null; do [ -z "$v" ] || ! LC_ALL=C kill -0 $v 2>&1 | grep -q "No such process" || kill -TERM $h; if [ -n "$s" ]; then pgrep -P $s | grep -qx $h || kill -TERM $h; elif [ $o = 1 ]; then pgrep -P 1 | grep -qx $h && kill -TERM $h; fi; sleep 1; done) </dev/null >/dev/null 2>&1 &]],
}

function KyckrParentWatch.start()
  if package.config:sub(1, 1) ~= KyckrParentWatch.UNIX_SEPARATOR then
    return
  end
  os.execute(KyckrParentWatch.SCRIPT)
end

KyckrJobFailure = {
  STATUS = 500,
  PLACE = "^[^\n]-%-handler%.lua:%d+: ",
}

function KyckrJobFailure.answer(failure)
  YonTopics.sent = {}
  local body = YonJson.encode({ error = KyckrJobFailure.text(failure) })
  return YonAnswers.envelope(KyckrJobFailure.STATUS, { ["content-type"] = { YonLimits.JSON_CONTENT_TYPE } }, body)
end

function KyckrJobFailure.text(failure)
  local text = YonFailures.message(failure):gsub(KyckrJobFailure.PLACE, "", 1)
  return text
end

function KyckrJobFailure.keep(failure)
  return failure
end

YonRunner = { loaded = false }

function YonRunner.main(program)
  KyckrParentWatch.start()
  YonFrames.output = io.stdout
  io.output(io.stderr)
  print = YonRunner.print
  if YonResourceFrames.enabled() then
    YonGateway = YonGatewayFrames
  end
  if YonWarm.enabled() then
    YonWarm.serve(program)
  end
  YonRunner.answer(program, YonInput.read())
  os.exit(0)
end

function YonRunner.answer(program, request)
  JobProgress.id = request.request_id
  local answer = YonTopics.add_to(YonRunner.run(program, request))
  if getmetatable(answer) == YonStream then
    return answer:send(YonFrames.output, request.request_id)
  end
  local ok, text = pcall(YonJson.encode, answer)
  if not ok then
    YonFailures.stop(YonJson.NOT_SERIALIZABLE)
  end
  if YonResourceFrames.enabled() or YonWarm.enabled() then
    return YonFrames.write(text)
  end
  YonFrames.output:write(text)
  YonFrames.output:flush()
end

function YonRunner.print(...)
  local parts = table.pack(...)
  for index = 1, parts.n do
    parts[index] = tostring(parts[index])
  end
  io.stderr:write(table.concat(parts, "\t", 1, parts.n), "\n")
end

function YonRunner.load(program)
  if YonRunner.loaded then
    return
  end
  local loaded, failure = pcall(dofile, program)
  if not loaded then
    YonFailures.stop(failure)
  end
  YonRunner.loaded = true
end

function YonRunner.run(program, request)
  YonRunner.load(program)
  local name = "Handler"
  if YonLimits.MIDDLEWARE_PHASES[request.operation] ~= nil then
    name = "Middleware"
  end
  local handler = rawget(_G, name)
  if type(handler) ~= "table" then
    YonFailures.stop("Module must define a table named " .. name .. ".")
  end
  local describe = JobProgress.is_in_job() and KyckrJobFailure.keep or debug.traceback
  local ok, answer = xpcall(YonInvocation.answer, describe, handler, request)
  if not ok then
    return YonRunner.rejected(answer)
  end
  return answer
end

function YonRunner.rejected(failure)
  local violations = type(failure) == "table" and failure.behavior_code == "validation" and failure.violations
  if type(violations) ~= "table" and JobProgress.is_in_job() then
    return KyckrJobFailure.answer(failure)
  end
  if type(violations) ~= "table" then
    YonFailures.stop(failure)
  end
  return { status = YonLimits.CHECK_REJECTED, violations = violations }
end

YonRunner.main(arg[1])
