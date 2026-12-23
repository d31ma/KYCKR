package main

import (
	"bytes"
	yoncontext "context"
	"encoding/json"
	"errors"
	"encoding/base64"
	"io"
	yoniter "iter"
	"net"
	"net/http"
	yonurl "net/url"
	"os"
	"os/exec"
	"reflect"
	"strconv"
	"strings"
	"syscall"
	"time"
	"unicode/utf8"
	"yonhandler/yoninvocation"
)

type yonRequest struct {
	raw     string
	fields  yonRequestFields
	refusal *yonResponse
}

type yonRequestFields struct {
	Operation  string              `json:"operation"`
	Route      string              `json:"route"`
	Target     string              `json:"target"`
	Method     string              `json:"method"`
	Headers    map[string][]string `json:"headers"`
	Parameters map[string]string   `json:"parameters"`
	Body       *yonRequestBody     `json:"body"`
	Arguments  []json.RawMessage   `json:"arguments"`
}

type yonRequestBody struct {
	Encoding string `json:"encoding"`
	Data     string `json:"data"`
}

func (request *yonRequest) Method() string {
	return request.fields.Method
}

func (request *yonRequest) Route() string {
	return request.fields.Route
}

func (request *yonRequest) Parameter(name string) string {
	return request.fields.Parameters[name]
}

func (request *yonRequest) Header(name string) string {
	for key, values := range request.fields.Headers {
		if strings.EqualFold(key, name) && len(values) > 0 {
			return values[0]
		}
	}
	return ""
}

func (request *yonRequest) Body() string {
	if request.fields.Body == nil {
		return ""
	}
	return request.fields.Body.Data
}

func (request *yonRequest) JSON(target any) error {
	return json.Unmarshal([]byte(request.Body()), target)
}

func (request *yonRequest) Raw() string {
	return request.raw
}

type yonResponse struct {
	status     int
	headers    map[string][]string
	body       string
	reader     io.ReadCloser
	stream     *yonEventStream
	violations []map[string]string
}

type yonCheckRejection interface {
	checkViolations() []map[string]string
}

func yonJSON(body string) *yonResponse {
	response := yonEmpty(200).Header("content-type", "application/json")
	response.body = body
	return response
}

func yonEmpty(status int) *yonResponse {
	return &yonResponse{status: status, headers: map[string][]string{}}
}

func (response *yonResponse) Status(status int) *yonResponse {
	response.status = status
	return response
}

func (response *yonResponse) Header(name string, value string) *yonResponse {
	response.headers[name] = append(response.headers[name], value)
	return response
}

type yonResponseFields struct {
	Status     int                 `json:"status"`
	Headers    map[string][]string `json:"headers"`
	Body       any                 `json:"body"`
	Violations []map[string]string `json:"violations,omitempty"`
}

func yonResponseBody(body string) any {
	if utf8.ValidString(body) {
		return body
	}
	return yonRequestBody{Encoding: "base64", Data: base64.StdEncoding.EncodeToString([]byte(body))}
}

func yonArgument[T any](request *yonRequest, index int) T {
	var value T
	if index >= len(request.fields.Arguments) {
		return value
	}
	raw := request.fields.Arguments[index]
	if json.Unmarshal(raw, &value) != nil {
		yonRefuseArgument(request, raw, reflect.TypeFor[T]())
	}
	return value
}

func yonRefuseArgument(request *yonRequest, raw json.RawMessage, kind reflect.Type) {
	reason := yonMisfit("body", kind, raw)
	if !yonIsBody(request, raw) {
		panic(errors.New("A route argument does not fit its Go type " + kind.String() + "."))
	}
	body, _ := json.Marshal(map[string]string{"error": "The request body does not fit: " + reason + ".", "part": "body", "field": ""})
	request.refusal = yonJSON(string(body)).Status(400)
	panic(errors.New("The request body does not fit."))
}

func yonIsBody(request *yonRequest, raw json.RawMessage) bool {
	var argument, body any
	return json.Unmarshal(raw, &argument) == nil && json.Unmarshal([]byte(request.Body()), &body) == nil && reflect.DeepEqual(argument, body)
}

func yonRefusable(request *yonRequest) (response *yonResponse) {
	defer func() {
		if request.refusal != nil {
			recover()
			response = request.refusal
		}
	}()
	return yonDispatch(request)
}

type yonValuePart struct {
	path string
	kind reflect.Type
	raw  json.RawMessage
}

func yonMisfit(path string, kind reflect.Type, raw json.RawMessage) string {
	if json.Unmarshal(raw, reflect.New(kind).Interface()) == nil {
		return ""
	}
	for _, part := range yonValueParts(path, kind, raw) {
		if misfit := yonMisfit(part.path, part.kind, part.raw); misfit != "" {
			return misfit
		}
	}
	return "'" + path + "' " + yonFitRule(kind)
}

func yonValueParts(path string, kind reflect.Type, raw json.RawMessage) []yonValuePart {
	if yonReadsItself(kind) {
		return nil
	}
	switch kind.Kind() {
	case reflect.Pointer:
		return []yonValuePart{{path, kind.Elem(), raw}}
	case reflect.Slice, reflect.Array:
		return yonItemParts(path, kind.Elem(), raw)
	case reflect.Struct:
		return yonFieldParts(path, kind, raw)
	}
	return nil
}

func yonReadsItself(kind reflect.Type) bool {
	return reflect.PointerTo(kind).Implements(reflect.TypeFor[json.Unmarshaler]())
}

func yonItemParts(path string, kind reflect.Type, raw json.RawMessage) []yonValuePart {
	var items []json.RawMessage
	_ = json.Unmarshal(raw, &items)
	parts := []yonValuePart{}
	for index, item := range items {
		parts = append(parts, yonValuePart{path + "[" + strconv.Itoa(index) + "]", kind, item})
	}
	return parts
}

func yonFieldParts(path string, kind reflect.Type, raw json.RawMessage) []yonValuePart {
	var present map[string]json.RawMessage
	_ = json.Unmarshal(raw, &present)
	parts := []yonValuePart{}
	for index := 0; index < kind.NumField(); index++ {
		parts = append(parts, yonFieldPart(path, kind.Field(index), raw, present)...)
	}
	return parts
}

func yonFieldPart(path string, field reflect.StructField, raw json.RawMessage, present map[string]json.RawMessage) []yonValuePart {
	tag := field.Tag.Get("json")
	if field.Anonymous && tag == "" {
		return []yonValuePart{{path, field.Type, raw}}
	}
	name, options, _ := strings.Cut(tag, ",")
	if name == "" {
		name = field.Name
	}
	value, found := present[name]
	if !found || tag == "-" || !field.IsExported() || strings.Contains(options, "string") {
		return nil
	}
	return []yonValuePart{{path + "." + name, field.Type, value}}
}

func yonFitRule(kind reflect.Type) string {
	if yonReadsItself(kind) {
		return "does not fit its type"
	}
	switch kind.Kind() {
	case reflect.Int, reflect.Int8, reflect.Int16, reflect.Int32, reflect.Int64:
		most := int64(^uint64(0)>>1) >> (64 - kind.Bits())
		return "must be a whole number from " + strconv.FormatInt(-most-1, 10) + " to " + strconv.FormatInt(most, 10)
	case reflect.Uint, reflect.Uint8, reflect.Uint16, reflect.Uint32, reflect.Uint64:
		return "must be a whole number from 0 to " + strconv.FormatUint(^uint64(0)>>(64-kind.Bits()), 10)
	}
	return "does not fit its type"
}

func yonNoRoute() error {
	return errors.New("No controller method answers this route.")
}

func yonIsCheckRejection(failure error) bool {
	var rejection yonCheckRejection
	return errors.As(failure, &rejection) && len(rejection.checkViolations()) > 0
}

func yonAnswer(value any, failures ...error) *yonResponse {
	for _, failure := range failures {
		if failure == nil {
			continue
		}
		var resourceError YonResourceError
		if errors.As(failure, &resourceError) {
			return yonJSON(`{"error":"Yon managed resource operation failed."}`).Status(500)
		}
		var rejection yonCheckRejection
		if errors.As(failure, &rejection) && len(rejection.checkViolations()) > 0 {
			return &yonResponse{status: 422, headers: map[string][]string{}, violations: rejection.checkViolations()}
		}
		return yonFailureAnswer(failure)
	}
	stream, isStream := value.(yonEventStream)
	if isStream {
		return &yonResponse{stream: &stream}
	}
	native, isNative := value.(*http.Response)
	if isNative {
		return yonNativeAnswer(native)
	}
	response, isResponse := value.(*yonResponse)
	if isResponse && response == nil {
		return yonEmpty(204)
	}
	if isResponse {
		return response
	}
	body, err := json.Marshal(value)
	if err != nil {
		return yonJSON(`{"error":"Handler returned an invalid JSON value."}`).Status(500)
	}
	return yonJSON(string(body))
}

func yonFailureAnswer(failure error) *yonResponse {
	if !yonInJob() {
		panic(failure)
	}
	body, _ := json.Marshal(map[string]string{"error": failure.Error()})
	return yonJSON(string(body)).Status(500)
}

func yonInJob() bool {
	return os.Getenv("KYCKR_JOB_PROGRESS") != ""
}

func yonNoValue(failure error) *yonResponse {
	if failure != nil {
		return yonAnswer(nil, failure)
	}
	return yonEmpty(204)
}

func yonNativeRequest(request *yonRequest) *http.Request {
	host := request.Header("host")
	if host == "" {
		host = "localhost"
	}
	target := request.fields.Target
	if target == "" {
		target = request.fields.Route
	}
	body := []byte(request.Body())
	if request.fields.Body != nil && request.fields.Body.Encoding == "base64" {
		body, _ = base64.StdEncoding.DecodeString(request.fields.Body.Data)
	}
	native, err := http.NewRequest(request.fields.Method, "http://"+host+target, bytes.NewReader(body))
	if err != nil {
		native, _ = http.NewRequest(request.fields.Method, "http://localhost/", bytes.NewReader(body))
	}
	for name, values := range request.fields.Headers {
		for _, value := range values {
			native.Header.Add(name, value)
		}
	}
	native.Host = host
	if address := request.Header("x-real-ip"); address != "" {
		native.RemoteAddr = net.JoinHostPort(address, "0")
	}
	deadline, _ := yoncontext.WithDeadline(yoncontext.Background(), yoninvocation.Deadline())
	return native.WithContext(deadline)
}

func yonNativeAnswer(native *http.Response) *yonResponse {
	if native == nil {
		return yonEmpty(204)
	}
	status := native.StatusCode
	if status == 0 {
		status = 200
	}
	response := yonEmpty(status)
	for name, values := range native.Header {
		response.headers[strings.ToLower(name)] = append([]string{}, values...)
	}
	if native.Body != nil {
		response.readBody(native)
	}
	return response
}

func yonHTTPResponse(status int, header http.Header, body string) *http.Response {
	return &http.Response{
		Status:        strconv.Itoa(status) + " " + http.StatusText(status),
		StatusCode:    status,
		Proto:         "HTTP/1.1",
		ProtoMajor:    1,
		ProtoMinor:    1,
		Header:        header,
		Body:          io.NopCloser(strings.NewReader(body)),
		ContentLength: int64(len(body)),
	}
}

type yonRelayMessage struct {
	Route   string              `json:"route"`
	Method  string              `json:"method"`
	Headers map[string][]string `json:"headers"`
	Body    yonRequestBody      `json:"body"`
}

func yonRelayPayload(request *http.Request) []byte {
	body := []byte{}
	if request.Body != nil {
		body, _ = io.ReadAll(request.Body)
		request.Body = io.NopCloser(bytes.NewReader(body))
	}
	headers := map[string][]string{}
	for name, values := range request.Header {
		headers[strings.ToLower(name)] = values
	}
	message := yonRelayMessage{
		Route:   request.URL.RequestURI(),
		Method:  request.Method,
		Headers: headers,
		Body:    yonRequestBody{Encoding: "utf8", Data: strings.ToValidUTF8(string(body), "\uFFFD")},
	}
	payload, _ := json.Marshal(message)
	return payload
}

type YonResourceError struct{}

func (YonResourceError) Error() string {
	return "Yon managed resource operation failed."
}

type JobProgress struct{}

func (JobProgress) Report(done uint64, total uint64, unit string, note string) error {
	path := os.Getenv("KYCKR_JOB_PROGRESS")
	if path == "" {
		return nil
	}
	if done < total && yonProgressIsFresh(path) {
		return nil
	}
	return yonWriteProgress(path, done, total, unit, note)
}

func (JobProgress) JobId() string {
	if !yonInJob() {
		return ""
	}
	return yoninvocation.RequestID()
}

func (JobProgress) Context() yoncontext.Context {
	return yoninvocation.Stop()
}

func (JobProgress) Stopped() bool {
	return yoninvocation.Stop().Err() != nil
}

func yonProgressIsFresh(path string) bool {
	written, failure := os.Stat(path)
	return failure == nil && time.Since(written.ModTime()) < 250*time.Millisecond
}

func yonWriteProgress(path string, done uint64, total uint64, unit string, note string) error {
	report := map[string]any{"done": done, "total": total, "unit": unit}
	if note != "" {
		report["text"] = note
	}
	payload, failure := json.Marshal(report)
	if failure != nil {
		return failure
	}
	next := path + ".next"
	if failure := os.WriteFile(next, payload, 0o600); failure != nil {
		return failure
	}
	return os.Rename(next, path)
}

type DataSource struct{}

func (DataSource) Query(sql string, parameters []any) (any, error) {
	return yonSQL(sql, parameters, "rows")
}

func (DataSource) Execute(sql string, parameters []any) (any, error) {
	return yonSQL(sql, parameters, "execute")
}

func (DataSource) Command(command map[string]any) (any, error) {
	return yonResourceCall(command)
}

func (DataSource) FindById(collection string, id string, target any) (bool, error) {
	return yonDocumentInto(map[string]any{"command": "findById", "collection": collection, "id": id}, target)
}

func (DataSource) Insert(collection string, document any) (string, error) {
	fields, err := yonDocumentFields(document)
	if err != nil {
		return "", err
	}
	var saved struct {
		ID string `json:"id"`
	}
	_, err = yonDocumentInto(map[string]any{"command": "insert", "collection": collection, "value": fields}, &saved)
	return saved.ID, err
}

func (DataSource) Patch(collection string, id string, fields any, target any) (bool, error) {
	changes, err := yonDocumentFields(fields)
	if err != nil {
		return false, err
	}
	return yonDocumentInto(map[string]any{"command": "patch", "collection": collection, "id": id, "value": changes}, target)
}

func (DataSource) DeleteById(collection string, id string) (bool, error) {
	return yonDocumentFlag(map[string]any{"command": "deleteById", "collection": collection, "id": id})
}

func (DataSource) Scroll(collection string, where map[string]any, cursor string, size int) (DocumentWindow, error) {
	command := map[string]any{"command": "scroll", "collection": collection, "where": where, "size": size}
	if cursor != "" {
		command["cursor"] = cursor
	}
	var window DocumentWindow
	_, err := yonDocumentInto(command, &window)
	return window, err
}

func (DataSource) CreateCollection(name string) error {
	_, err := yonDocumentFlag(map[string]any{"command": "createCollection", "collection": name})
	return err
}

func (DataSource) DropCollection(name string) (bool, error) {
	return yonDocumentFlag(map[string]any{"command": "dropCollection", "collection": name})
}

func (DataSource) CollectionExists(name string) (bool, error) {
	return yonDocumentFlag(map[string]any{"command": "collectionExists", "collection": name})
}

type NamedLock struct{}

type YonLockBusyError struct{}

func (YonLockBusyError) Error() string {
	return "Yon named lock was not free in time."
}

func (NamedLock) Hold(name string, work func() error) error {
	held, err := yonLockCall("hold", name)
	if err != nil {
		return err
	}
	if !held {
		return YonLockBusyError{}
	}
	defer yonLockCall("release", name)
	return work()
}

func yonLockCall(action string, name string) (bool, error) {
	value, err := yonResourceCall(map[string]any{"operation": "lock", "action": action, "name": name})
	answer, _ := value.(map[string]any)
	held, _ := answer["held"].(bool)
	return held, err
}

type OutgoingHosts struct{}

type OutgoingHostRefusedError struct {
	Reason string
}

func (refused OutgoingHostRefusedError) Error() string {
	return "The outgoing host cannot be tried: " + refused.Reason
}

func (OutgoingHosts) Try(group string, host string, port int) (*http.Client, error) {
	return kyckrTryHost(group, host, port, false)
}

func (OutgoingHosts) TryLocal(group string, host string, port int) (*http.Client, error) {
	return kyckrTryHost(group, host, port, true)
}

func kyckrTryHost(group string, host string, port int, local bool) (*http.Client, error) {
	command := map[string]any{"operation": "outgoingHost", "group": group, "host": host, "port": port, "local": local}
	var answer struct {
		Proxy   string `json:"proxy"`
		Refused string `json:"refused"`
	}
	_, err := yonResourceInto(command, &answer, yonResourceWait())
	if err != nil {
		return nil, OutgoingHostRefusedError{Reason: "only a method that changes the outgoing hosts of a group may try a host, and only while its request runs."}
	}
	if answer.Refused != "" {
		return nil, OutgoingHostRefusedError{Reason: answer.Refused}
	}
	return kyckrTrialClient(answer.Proxy)
}

func kyckrTrialClient(address string) (*http.Client, error) {
	proxy, err := yonurl.Parse(address)
	if err != nil {
		return nil, OutgoingHostRefusedError{Reason: "the server gave no usable guard address."}
	}
	transport := &http.Transport{Proxy: http.ProxyURL(proxy), DisableKeepAlives: true, ForceAttemptHTTP2: true}
	return &http.Client{Transport: transport}, nil
}

func (DataSource) Publish(topic string, payload any, key string) (string, error) {
	command := map[string]any{"operation": "queue", "command": "publish", "topic": topic, "payload": payload}
	if key != "" {
		command["key"] = key
	}
	var id string
	_, err := yonResourceInto(command, &id, yonResourceWait())
	return id, err
}

func (DataSource) Claim(topic string, group string, maxMessages int, leaseMs int) ([]QueueDelivery, error) {
	command := map[string]any{"operation": "queue", "command": "claim", "topic": topic, "group": group, "maxMessages": maxMessages, "leaseMs": leaseMs}
	deliveries := []QueueDelivery{}
	_, err := yonResourceInto(command, &deliveries, yonResourceWait())
	return deliveries, err
}

func (DataSource) Ack(topic string, group string, delivery QueueDelivery) error {
	command := map[string]any{"operation": "queue", "command": "ack", "topic": topic, "group": group, "id": delivery.ID, "receipt": delivery.Receipt}
	_, err := yonResourceInto(command, nil, yonResourceWait())
	return err
}

func (DataSource) Nack(topic string, group string, delivery QueueDelivery, delayMs int) error {
	command := map[string]any{"operation": "queue", "command": "nack", "topic": topic, "group": group, "id": delivery.ID, "receipt": delivery.Receipt, "delayMs": delayMs}
	_, err := yonResourceInto(command, nil, yonResourceWait())
	return err
}

type DocumentWindow struct {
	Content    json.RawMessage `json:"content"`
	NextCursor string          `json:"nextCursor"`
}

func (window DocumentWindow) Decode(target any) error {
	return json.Unmarshal(window.Content, target)
}

type QueueDelivery struct {
	ID      string          `json:"id"`
	Receipt string          `json:"receipt"`
	Attempt int             `json:"attempt"`
	Payload json.RawMessage `json:"payload"`
}

func (delivery QueueDelivery) Decode(target any) error {
	return json.Unmarshal(delivery.Payload, target)
}

func yonDocumentFields(value any) (map[string]any, error) {
	encoded, err := json.Marshal(value)
	if err != nil {
		return nil, YonResourceError{}
	}
	decoder := json.NewDecoder(bytes.NewReader(encoded))
	decoder.UseNumber()
	var fields map[string]any
	if decoder.Decode(&fields) != nil || fields == nil {
		return nil, YonResourceError{}
	}
	return fields, nil
}

func yonDocumentFlag(command map[string]any) (bool, error) {
	var flag bool
	_, err := yonDocumentInto(command, &flag)
	return flag, err
}

func yonDocumentInto(command map[string]any, target any) (bool, error) {
	command["operation"] = "document"
	return yonResourceInto(command, target, yonResourceWait())
}

func yonResourceInto(command map[string]any, target any, timeout time.Duration) (bool, error) {
	body, err := json.Marshal(command)
	if err != nil {
		return false, YonResourceError{}
	}
	answer, err := yonResourceExchange(body, timeout)
	if err != nil || !json.Valid(answer) {
		return false, YonResourceError{}
	}
	if string(bytes.TrimSpace(answer)) == "null" {
		return false, nil
	}
	if target != nil && json.Unmarshal(answer, target) != nil {
		return false, YonResourceError{}
	}
	return true, nil
}

func yonSQL(sql string, parameters []any, mode string) (any, error) {
	if parameters == nil {
		parameters = []any{}
	}
	command := map[string]any{"operation": "sql", "sql": sql, "parameters": parameters, "mode": mode}
	return yonResourceCall(command)
}

type RedisTemplate struct{}

func (RedisTemplate) Get(key string) (any, error) {
	return yonRedis("get", key, map[string]any{})
}

func (RedisTemplate) Set(key string, value any, ttlSeconds int) (any, error) {
	return yonRedis("set", key, map[string]any{"value": value, "ttlSeconds": ttlSeconds})
}

func (RedisTemplate) Delete(key string) (any, error) {
	return yonRedis("delete", key, map[string]any{})
}

func yonRedis(command string, key string, fields map[string]any) (any, error) {
	fields["operation"] = "redis"
	fields["command"] = command
	fields["key"] = key
	return yonResourceCall(fields)
}

const yonResourceBodyLimit = 1024 * 1024
const yonResourceHeadLimit = 8192
const yonResourceAnswerMargin = time.Second

func yonResourceWait() time.Duration {
	timeLeft := yoninvocation.TimeLeft()
	if timeLeft < 0 {
		timeLeft = 0
	}
	return timeLeft + yonResourceAnswerMargin
}

func yonResourceCall(command map[string]any) (any, error) {
	body, err := json.Marshal(command)
	if err != nil {
		return nil, YonResourceError{}
	}
	answer, err := yonResourceExchange(body, yonResourceWait())
	if err != nil || !json.Valid(answer) {
		return nil, YonResourceError{}
	}
	decoder := json.NewDecoder(bytes.NewReader(answer))
	decoder.UseNumber()
	var value any
	if decoder.Decode(&value) != nil {
		return nil, YonResourceError{}
	}
	return value, nil
}

func yonResourceExchange(body []byte, timeout time.Duration) ([]byte, error) {
	address, isLoopback := yonResourceAddress(yoninvocation.ResourceEndpoint())
	token := yoninvocation.ResourceToken()
	if !isLoopback || !yonResourceToken(token) || len(body) > yonResourceBodyLimit {
		return nil, YonResourceError{}
	}
	deadline := time.Now().Add(timeout)
	dialer := net.Dialer{Deadline: deadline}
	connection, err := dialer.Dial("tcp", address)
	if err != nil {
		return nil, YonResourceError{}
	}
	defer connection.Close()
	connection.SetDeadline(deadline)
	head := "POST / HTTP/1.1\r\n" +
		"Host: " + address + "\r\n" +
		"Authorization: Bearer " + token + "\r\n" +
		"Content-Type: application/json\r\n" +
		"Content-Length: " + strconv.Itoa(len(body)) + "\r\n" +
		"Connection: close\r\n\r\n"
	if _, err := connection.Write(append([]byte(head), body...)); err != nil {
		return nil, YonResourceError{}
	}
	longestResponse := yonResourceHeadLimit + yonResourceBodyLimit + 1
	response, err := io.ReadAll(io.LimitReader(connection, int64(longestResponse)))
	if err != nil {
		return nil, YonResourceError{}
	}
	return yonResourceAnswer(response)
}

func yonResourceAddress(endpoint string) (string, bool) {
	port, hasHost := strings.CutPrefix(endpoint, "http://127.0.0.1:")
	port, hasSlash := strings.CutSuffix(port, "/")
	if !hasHost || !hasSlash || len(port) == 0 || len(port) > 5 || !yonDigits(port) {
		return "", false
	}
	number, _ := strconv.Atoi(port)
	if number < 1 || number > 65535 {
		return "", false
	}
	return "127.0.0.1:" + port, true
}

func yonResourceToken(token string) bool {
	if len(token) != 64 {
		return false
	}
	for _, character := range token {
		isDigit := character >= '0' && character <= '9'
		isLetter := character >= 'a' && character <= 'f'
		if !isDigit && !isLetter {
			return false
		}
	}
	return true
}

func yonDigits(text string) bool {
	for _, character := range text {
		if character < '0' || character > '9' {
			return false
		}
	}
	return true
}

func yonResourceAnswer(response []byte) ([]byte, error) {
	split := bytes.Index(response, []byte("\r\n\r\n"))
	if split < 0 || split > yonResourceHeadLimit || !bytes.HasPrefix(response, []byte("HTTP/1.1 200 ")) {
		return nil, YonResourceError{}
	}
	head := response[:split]
	body := response[split+4:]
	if len(body) > yonResourceBodyLimit || !utf8.Valid(head) || !utf8.Valid(body) {
		return nil, YonResourceError{}
	}
	length, isValid := yonContentLength(string(head))
	if !isValid || length != len(body) {
		return nil, YonResourceError{}
	}
	return body, nil
}

func yonContentLength(head string) (int, bool) {
	length := -1
	lines := strings.Split(head, "\r\n")
	for _, line := range lines[1:] {
		name, value, hasColon := strings.Cut(line, ":")
		if !hasColon || strings.EqualFold(name, "transfer-encoding") {
			return 0, false
		}
		if !strings.EqualFold(name, "content-length") {
			continue
		}
		value = strings.TrimSpace(value)
		if length >= 0 || len(value) == 0 || !yonDigits(value) {
			return 0, false
		}
		number, err := strconv.Atoi(value)
		if err != nil {
			return 0, false
		}
		length = number
	}
	return length, length >= 0
}

type YonLogWriter struct{}

var YonLog = YonLogWriter{}

func (YonLogWriter) Debug(message string, fields ...map[string]any) { yonLogWrite("debug", message, fields) }

func (YonLogWriter) Info(message string, fields ...map[string]any) { yonLogWrite("info", message, fields) }

func (YonLogWriter) Warn(message string, fields ...map[string]any) { yonLogWrite("warn", message, fields) }

func (YonLogWriter) Error(message string, fields ...map[string]any) { yonLogWrite("error", message, fields) }

func yonLogWrite(level string, message string, fields []map[string]any) {
	merged := map[string]any{}
	for _, group := range fields {
		for name, value := range group {
			merged[name] = value
		}
	}
	record := map[string]any{"event": "yon.log", "level": level, "message": message, "fields": merged}
	line, err := json.Marshal(record)
	if err != nil {
		delete(record, "fields")
		line, _ = json.Marshal(record)
	}
	_, _ = os.Stderr.Write(append(line, '\n'))
}

type YonGatewayClient struct{}

var YonGateway = YonGatewayClient{}

func (YonGatewayClient) Call(key string, arguments string) string {
	quotedKey, _ := json.Marshal(key)
	body := `{"operation":"gateway","key":` + string(quotedKey) + `,"arguments":` + arguments + `}`
	if len(body) > yonResourceBodyLimit {
		return yonGatewayFailure("invalid")
	}
	timeLeft := yoninvocation.TimeLeft()
	if timeLeft <= 0 {
		return yonGatewayFailure("timeout")
	}
	answer, err := yonResourceExchange([]byte(body), timeLeft+time.Second)
	if err != nil && yoninvocation.TimeLeft() <= 0 {
		return yonGatewayFailure("timeout")
	}
	if err != nil || !yonGatewayAnswer(answer) {
		return yonGatewayFailure("adapter")
	}
	return string(answer)
}

func yonGatewayAnswer(answer []byte) bool {
	var fields map[string]json.RawMessage
	if json.Unmarshal(answer, &fields) != nil || fields == nil {
		return false
	}
	if _, hasResult := fields["result"]; hasResult {
		return true
	}
	var kind string
	return json.Unmarshal(fields["error"], &kind) == nil
}

func yonGatewayFailure(kind string) string {
	return `{"error":"` + kind + `"}`
}

const yonRelayStdoutLimit = 16 * 1024 * 1024
const yonRelayStderrLimit = 64 * 1024

type yonRelayOutput struct {
	limit      int
	kept       []byte
	overflowed bool
}

func (output *yonRelayOutput) Write(chunk []byte) (int, error) {
	room := output.limit - len(output.kept)
	if len(chunk) > room {
		output.overflowed = true
		output.kept = append(output.kept, chunk[:room]...)
		return len(chunk), nil
	}
	output.kept = append(output.kept, chunk...)
	return len(chunk), nil
}

func Relay(command []string, request *http.Request) *http.Response {
	if len(command) == 0 {
		return yonRelayFailure("start")
	}
	timeLeft := yoninvocation.TimeLeft()
	if timeLeft <= 0 {
		return yonRelayFailure("timeout")
	}
	stdout := &yonRelayOutput{limit: yonRelayStdoutLimit}
	stderr := &yonRelayOutput{limit: yonRelayStderrLimit}
	child := exec.Command(command[0], command[1:]...)
	child.Env = yoninvocation.RelayEnvironment()
	child.Stdin = bytes.NewReader(yonRelayPayload(request))
	child.Stdout = stdout
	child.Stderr = stderr
	if child.Start() != nil {
		return yonRelayFailure("start")
	}
	finished := make(chan error, 1)
	go func() {
		finished <- child.Wait()
	}()
	timer := time.NewTimer(timeLeft)
	defer timer.Stop()
	select {
	case <-timer.C:
		child.Process.Kill()
		return yonRelayFailure("timeout")
	case err := <-finished:
		return yonRelayResult(err, stdout)
	}
}

func yonRelayResult(err error, stdout *yonRelayOutput) *http.Response {
	if stdout.overflowed {
		return yonRelayFailure("overflow")
	}
	if err != nil {
		return yonRelayFailure("exit")
	}
	if !utf8.Valid(stdout.kept) {
		return yonRelayFailure("protocol")
	}
	response := yonEnvelope(stdout.kept)
	if response == nil {
		return yonRelayFailure("protocol")
	}
	return response
}

type yonRelayFailureEvent struct {
	Event     string `json:"event"`
	RequestID string `json:"request_id"`
	Category  string `json:"category"`
}

func yonRelayFailure(category string) *http.Response {
	event := yonRelayFailureEvent{Event: "handler.relay_failed", RequestID: yoninvocation.RequestID(), Category: category}
	line, _ := json.Marshal(event)
	os.Stderr.Write(append(line, '\n'))
	header := http.Header{"Content-Type": {"application/json"}}
	return yonHTTPResponse(502, header, `{"error":"Component invocation failed."}`)
}

func yonEnvelope(output []byte) *http.Response {
	var envelope map[string]json.RawMessage
	if json.Unmarshal(output, &envelope) != nil || envelope == nil {
		return nil
	}
	header := http.Header{"Content-Type": {"application/json"}}
	var headers map[string]json.RawMessage
	if json.Unmarshal(envelope["headers"], &headers) == nil && len(headers) > 0 {
		header = http.Header{}
		for name, value := range headers {
			var items []json.RawMessage
			if json.Unmarshal(value, &items) != nil || len(items) == 0 {
				header.Add(name, yonEnvelopeText(value))
				continue
			}
			for _, item := range items {
				header.Add(name, yonEnvelopeText(item))
			}
		}
	}
	return yonHTTPResponse(yonEnvelopeStatus(envelope["status"]), header, yonEnvelopeText(envelope["body"]))
}

func yonEnvelopeStatus(value json.RawMessage) int {
	var number float64
	if json.Unmarshal(value, &number) != nil || number < 1 {
		return 200
	}
	if number > 65535 {
		return 65535
	}
	return int(number)
}

func yonEnvelopeText(value json.RawMessage) string {
	var text string
	if json.Unmarshal(value, &text) == nil {
		return text
	}
	if len(value) == 0 || string(value) == "null" {
		return ""
	}
	return string(value)
}

type SocketSession struct {
	id       string
	request  *yonRequest
	inbox    []string
	closed   bool
	sessions []string
	answered bool
}

type SocketPeer struct {
	session *SocketSession
	id      string
}

type yonSocketFrame struct {
	Kind      string          `json:"kind"`
	RequestID string          `json:"request_id"`
	Body      *yonRequestBody `json:"body"`
	Sessions  []string        `json:"sessions"`
}

type yonSocketEndpoint interface {
	Open(session *SocketSession) error
	Message(session *SocketSession, data string) error
	Close(session *SocketSession) error
	Fail(session *SocketSession, failure error) error
}

func (session *SocketSession) ID() string {
	return session.id
}

func (session *SocketSession) Request() *http.Request {
	return yonNativeRequest(session.request).WithContext(yoncontext.Background())
}

func (session *SocketSession) Send(message any) error {
	return session.send(message, "")
}

func (session *SocketSession) Close() error {
	session.closed = true
	return session.write(map[string]any{"kind": "close"})
}

func (session *SocketSession) OpenSessions() []SocketPeer {
	session.answered = false
	if session.write(map[string]any{"kind": "sessions"}) != nil {
		return nil
	}
	for !session.answered && !session.closed {
		session.receive()
	}
	peers := []SocketPeer{}
	for _, id := range session.sessions {
		peers = append(peers, SocketPeer{session: session, id: id})
	}
	return peers
}

func (peer SocketPeer) ID() string {
	return peer.id
}

func (peer SocketPeer) Send(message any) error {
	return peer.session.send(message, peer.id)
}

func (session *SocketSession) send(message any, to string) error {
	data, failure := json.Marshal(message)
	if failure != nil {
		return failure
	}
	frame := map[string]any{"kind": "event", "body": map[string]string{"encoding": "utf8", "data": string(data)}}
	if to != "" {
		frame["to"] = to
	}
	return session.write(frame)
}

func (session *SocketSession) write(frame map[string]any) error {
	return yonWriteFrame(frame, session.id)
}

func yonWriteFrame(frame map[string]any, requestID string) error {
	frame["protocol_version"] = 2
	frame["request_id"] = requestID
	payload, failure := json.Marshal(frame)
	if failure != nil {
		return failure
	}
	_, failure = os.Stdout.Write(yonFramed(payload))
	return failure
}

func yonFramed(payload []byte) []byte {
	length := len(payload)
	prefix := []byte{byte(length >> 24), byte(length >> 16), byte(length >> 8), byte(length)}
	return append(prefix, payload...)
}

func (session *SocketSession) receive() {
	payload, open := yoninvocation.ReadFrame()
	var frame yonSocketFrame
	if !open || json.Unmarshal(payload, &frame) != nil {
		session.closed = true
		return
	}
	if frame.RequestID != session.id {
		os.Exit(70)
	}
	switch frame.Kind {
	case "message":
		if frame.Body != nil {
			session.inbox = append(session.inbox, frame.Body.Data)
		}
	case "sessions":
		session.sessions = frame.Sessions
		session.answered = true
	default:
		session.closed = true
	}
}

func (session *SocketSession) next() (string, bool) {
	for len(session.inbox) == 0 && !session.closed {
		session.receive()
	}
	if len(session.inbox) == 0 {
		return "", false
	}
	data := session.inbox[0]
	session.inbox = session.inbox[1:]
	return data, true
}

func yonSocketRead(data string, target any) error {
	return json.Unmarshal([]byte(data), target)
}

func yonSocketCall(action func() error) (failure error) {
	yoninvocation.Renew()
	defer func() {
		if recover() != nil {
			failure = errors.New("A socket method panicked.")
		}
	}()
	return action()
}

func yonSocketAttempt(session *SocketSession, endpoint yonSocketEndpoint, action func() error) {
	failure := yonSocketCall(action)
	if failure == nil {
		return
	}
	line, _ := json.Marshal(map[string]string{
		"event":      "handler.socket_failed",
		"request_id": session.id,
		"message":    failure.Error(),
	})
	os.Stderr.Write(append(line, '\n'))
	yonSocketCall(func() error { return endpoint.Fail(session, failure) })
}

func yonSocketRun(endpoint yonSocketEndpoint, request *yonRequest) {
	session := &SocketSession{id: yoninvocation.RequestID(), request: request}
	yonSocketAttempt(session, endpoint, func() error { return endpoint.Open(session) })
	for {
		data, open := session.next()
		if !open {
			break
		}
		yonSocketAttempt(session, endpoint, func() error { return endpoint.Message(session, data) })
	}
	yonSocketCall(func() error { return endpoint.Close(session) })
	os.Exit(0)
}

type yonEventStream struct {
	run func(send func(item any) error) error
}

func yonStream[T any](items yoniter.Seq[T]) yonEventStream {
	return yonEventStream{run: func(send func(item any) error) error {
		for item := range items {
			if failure := send(item); failure != nil {
				return failure
			}
		}
		return nil
	}}
}

func yonStreamWithFailures[T any](items yoniter.Seq2[T, error]) yonEventStream {
	return yonEventStream{run: func(send func(item any) error) error {
		for item, failure := range items {
			if failure != nil {
				return failure
			}
			if failure := send(item); failure != nil {
				return failure
			}
		}
		return nil
	}}
}

func (stream *yonEventStream) answer() bool {
	if yonStreamCall(stream) == nil {
		if yoninvocation.Warm() {
			yonWriteFrame(map[string]any{"kind": "end"}, yoninvocation.RequestID())
		}
		return true
	}
	yonWriteFrame(map[string]any{
		"kind":    "response",
		"status":  500,
		"headers": map[string][]string{},
		"error":   map[string]any{"code": "KY2204", "message": "The handler stream failed.", "retryable": false},
	}, yoninvocation.RequestID())
	return false
}

func yonStreamCall(stream *yonEventStream) (failure error) {
	defer func() {
		if recover() != nil {
			failure = errors.New("A stream method panicked.")
		}
	}()
	return stream.run(yonStreamSend)
}

func yonStreamSend(item any) error {
	data, failure := json.Marshal(item)
	if failure != nil {
		return failure
	}
	frame := map[string]any{"kind": "event", "body": map[string]string{"encoding": "utf8", "data": string(data)}}
	return yonWriteFrame(frame, yoninvocation.RequestID())
}

const yonInlineBodyLimit = 8 * 1024 * 1024
const yonBodyPieceBytes = 256 * 1024

type yonPieceWriter struct{}

func (response *yonResponse) readBody(native *http.Response) {
	if yonStreamsBody(native) {
		response.streamBody(native.ContentLength, native.Body)
		return
	}
	body, _ := io.ReadAll(native.Body)
	native.Body.Close()
	if kyckrWrongLength(native.ContentLength, len(body)) {
		response.streamBody(native.ContentLength, io.NopCloser(bytes.NewReader(body)))
		return
	}
	response.body = string(body)
}

func (response *yonResponse) streamBody(length int64, body io.ReadCloser) {
	response.reader = body
	if length >= 0 {
		response.headers["content-length"] = []string{strconv.FormatInt(length, 10)}
	}
}

func kyckrWrongLength(declared int64, size int) bool {
	return yoninvocation.Warm() && declared > 0 && declared != int64(size)
}

func yonStreamsBody(native *http.Response) bool {
	unknown := native.ContentLength < 0
	large := native.ContentLength > yonInlineBodyLimit
	return yoninvocation.Warm() && (unknown || large)
}

func (response *yonResponse) sendPieces() bool {
	defer response.reader.Close()
	head := map[string]any{"kind": "head", "status": response.status, "headers": response.headers}
	if yonWriteFrame(head, yoninvocation.RequestID()) != nil {
		return false
	}
	source := struct{ io.Reader }{response.reader}
	_, failure := io.CopyBuffer(yonPieceWriter{}, source, make([]byte, yonBodyPieceBytes))
	return yonEndPieces(failure)
}

func (yonPieceWriter) Write(piece []byte) (int, error) {
	body := map[string]string{"encoding": "base64", "data": base64.StdEncoding.EncodeToString(piece)}
	failure := yonWriteFrame(map[string]any{"kind": "piece", "body": body}, yoninvocation.RequestID())
	return len(piece), failure
}

func yonEndPieces(failure error) bool {
	end := map[string]any{"kind": "end"}
	if failure != nil {
		end["error"] = map[string]any{"code": "KY2204", "message": "The handler body failed.", "retryable": false}
	}
	written := yonWriteFrame(end, yoninvocation.RequestID())
	return written == nil && failure == nil
}

func yonSendLoopbackThroughGuard() {
	guard := os.Getenv("YON_OUTGOING_PROXY")
	if guard == "" {
		return
	}
	address, err := yonurl.Parse(guard)
	if err != nil {
		return
	}
	transport, ok := http.DefaultTransport.(*http.Transport)
	if !ok {
		return
	}
	transport.Proxy = http.ProxyURL(address)
}

func main() {
	go kyckrWatchParent()
	yonSendLoopbackThroughGuard()
	if !yoninvocation.Warm() {
		yonServe(yoninvocation.Request())
		return
	}
	os.Stdout.Write(yonFramed([]byte(`{"protocol_version":2,"kind":"ready"}`)))
	for yoninvocation.Next() {
		if !yonServe(yoninvocation.Request()) {
			return
		}
	}
}

func kyckrWatchParent() {
	parent := os.Getppid()
	for os.Getppid() == parent && kyckrServerRuns() {
		time.Sleep(time.Second)
	}
	os.Exit(0)
}

func kyckrServerRuns() bool {
	server, failure := strconv.Atoi(os.Getenv("KYCKR_SERVER_PROCESS"))
	if failure != nil {
		return true
	}
	process, _ := os.FindProcess(server)
	return !errors.Is(process.Signal(syscall.Signal(0)), os.ErrProcessDone)
}

func yonServe(raw string) bool {
	request := &yonRequest{raw: raw}
	if json.Unmarshal([]byte(raw), &request.fields) != nil {
		return false
	}
	response := yonRefusable(request)
	if response.stream != nil {
		return response.stream.answer()
	}
	if response.reader != nil {
		return response.sendPieces()
	}
	answer := yonResponseFields{Status: response.status, Headers: response.headers, Body: yonResponseBody(response.body), Violations: response.violations}
	output, err := json.Marshal(answer)
	if err != nil {
		return false
	}
	if yoninvocation.Warm() {
		output = yonFramed(output)
	}
	_, err = os.Stdout.Write(output)
	return err == nil
}

func yonModel[T any](request *yonRequest) (T, *yonResponse) {
	var model T
	decoder := json.NewDecoder(strings.NewReader(request.Body()))
	decoder.DisallowUnknownFields()
	if failure := decoder.Decode(&model); failure != nil {
		return model, yonModelRefusal(failure.Error())
	}
	if missing := yonMissingField(request.Body(), reflect.TypeOf(model)); missing != "" {
		return model, yonModelRefusal("'body." + missing + "' is required")
	}
	return model, nil
}

func yonMissingField(body string, model reflect.Type) string {
	var present map[string]json.RawMessage
	if model.Kind() != reflect.Struct || json.Unmarshal([]byte(body), &present) != nil {
		return ""
	}
	for index := 0; index < model.NumField(); index++ {
		name, required := yonRequiredField(model.Field(index))
		if _, found := present[name]; required && !found {
			return name
		}
	}
	return ""
}

func yonRequiredField(field reflect.StructField) (string, bool) {
	parts := strings.Split(field.Tag.Get("json"), ",")
	name := parts[0]
	if name == "" {
		name = field.Name
	}
	optional := name == "-" || !field.IsExported() || field.Type.Kind() == reflect.Pointer
	for _, option := range parts[1:] {
		optional = optional || option == "omitempty" || option == "omitzero"
	}
	return name, !optional
}

func yonModelRefusal(reason string) *yonResponse {
	message := "The job input does not fit: " + strings.TrimPrefix(reason, "json: ") + "."
	os.Stderr.WriteString(message + "\n")
	body, _ := json.Marshal(map[string]string{"error": message, "part": "body", "field": ""})
	return yonJSON(string(body)).Status(400)
}
