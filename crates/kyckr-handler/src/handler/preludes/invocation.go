package yoninvocation

import (
	"context"
	"encoding/json"
	"io"
	"math"
	"os"
	"strings"
	"time"
)

type invocation struct {
	request     string
	deadline    time.Time
	budget      time.Duration
	requestID   string
	environment []string
	resources   requestResources
	warm        bool
	stop        context.Context
}

type requestResources struct {
	Endpoint string `json:"endpoint"`
	Token    string `json:"token"`
}

const defaultDeadlineMilliseconds = 30_000.0
const longestDeadlineSeconds = 86_400.0
const largestFrameBytes = 16 * 1024 * 1024
const protocolErrorExitCode = 70

var current = begin()

func begin() invocation {
	started := time.Now()
	environment := relayEnvironment()
	if os.Getenv("KYCKR_HANDLER_WARM") == "1" {
		return invocation{requestID: "unknown", environment: environment, warm: true, stop: context.Background()}
	}
	resources := requestResources{Endpoint: os.Getenv("KYCKR_RESOURCE_ENDPOINT"), Token: os.Getenv("KYCKR_RESOURCE_TOKEN")}
	return opened(started, readRequest(), resources, environment)
}

func opened(started time.Time, request []byte, resources requestResources, environment []string) invocation {
	var fields map[string]any
	json.Unmarshal(request, &fields)
	seconds := deadlineMilliseconds(fields) / 1000
	seconds = math.Min(math.Max(seconds, 0), longestDeadlineSeconds)
	budget := time.Duration(seconds * float64(time.Second))
	id := requestID(fields)
	return invocation{
		request:     string(request),
		deadline:    started.Add(budget),
		budget:      budget,
		requestID:   id,
		environment: environment,
		resources:   resources,
		stop:        stopOf(id),
	}
}

func watchesStop() bool {
	return os.Getenv("KYCKR_JOB_STOP_FRAMES") == "1"
}

func stopOf(requestID string) context.Context {
	if !watchesStop() {
		return context.Background()
	}
	stop, cancel := context.WithCancel(context.Background())
	go awaitStop(keptInput(), requestID, cancel)
	return stop
}

func keptInput() *os.File {
	input := os.Stdin
	empty, failure := os.Open(os.DevNull)
	if failure == nil {
		os.Stdin = empty
	}
	return input
}

func awaitStop(input io.Reader, requestID string, stop context.CancelFunc) {
	defer stop()
	for {
		frame, failure := readFrame(input)
		if failure != nil || isStop(frame, requestID) {
			return
		}
	}
}

func isStop(frame []byte, id string) bool {
	var fields map[string]any
	json.Unmarshal(frame, &fields)
	return fields["kind"] == "cancel" && requestID(fields) == id
}

func readRequest() []byte {
	if os.Getenv("KYCKR_SOCKET_FRAMES") != "1" && !watchesStop() {
		request, _ := io.ReadAll(os.Stdin)
		return request
	}
	request, _ := ReadFrame()
	return request
}

func ReadFrame() ([]byte, bool) {
	payload, failure := readFrame(os.Stdin)
	return payload, failure == nil
}

func readFrame(input io.Reader) ([]byte, error) {
	prefix := make([]byte, 4)
	if _, failure := io.ReadFull(input, prefix); failure != nil {
		return nil, failure
	}
	length := int(prefix[0])<<24 | int(prefix[1])<<16 | int(prefix[2])<<8 | int(prefix[3])
	if length > largestFrameBytes {
		os.Exit(protocolErrorExitCode)
	}
	payload := make([]byte, length)
	if _, failure := io.ReadFull(input, payload); failure != nil {
		return nil, io.ErrUnexpectedEOF
	}
	return payload, nil
}

func Warm() bool {
	return current.warm
}

func Next() bool {
	frame, failure := readFrame(os.Stdin)
	if failure == io.EOF {
		return false
	}
	if failure != nil {
		os.Exit(protocolErrorExitCode)
	}
	request, resources := withoutResources(frame)
	current = opened(time.Now(), request, resources, current.environment)
	current.warm = true
	return true
}

func withoutResources(frame []byte) ([]byte, requestResources) {
	var fields map[string]json.RawMessage
	if json.Unmarshal(frame, &fields) != nil || fields == nil {
		os.Exit(protocolErrorExitCode)
	}
	var operation string
	json.Unmarshal(fields["operation"], &operation)
	if operation == "socket.open" {
		os.Exit(protocolErrorExitCode)
	}
	found, hasResources := fields["resources"]
	if !hasResources {
		return frame, requestResources{}
	}
	delete(fields, "resources")
	var resources requestResources
	if json.Unmarshal(found, &resources) != nil {
		resources = requestResources{}
	}
	request, failure := json.Marshal(fields)
	if failure != nil {
		os.Exit(protocolErrorExitCode)
	}
	return request, resources
}

func Stop() context.Context {
	return current.stop
}

func Renew() {
	current.deadline = time.Now().Add(current.budget)
}

func deadlineMilliseconds(fields map[string]any) float64 {
	milliseconds, isNumber := fields["deadline_ms"].(float64)
	if !isNumber {
		return defaultDeadlineMilliseconds
	}
	return milliseconds
}

func requestID(fields map[string]any) string {
	id, isText := fields["request_id"].(string)
	if !isText {
		return "unknown"
	}
	return id
}

func relayEnvironment() []string {
	kept := []string{}
	for _, entry := range os.Environ() {
		name, _, _ := strings.Cut(entry, "=")
		upper := strings.ToUpper(name)
		if upper == "APPLICATION_JSON" || upper == "KYCKR_APPLICATION_JSON" || upper == "KYCKR_HANDLER_WARM" || strings.HasPrefix(upper, "KYCKR_RESOURCE_") {
			continue
		}
		kept = append(kept, entry)
	}
	return kept
}

func Request() string {
	return current.request
}

func Deadline() time.Time {
	return current.deadline
}

func TimeLeft() time.Duration {
	return time.Until(current.deadline)
}

func RequestID() string {
	return current.requestID
}

func RelayEnvironment() []string {
	return append([]string{}, current.environment...)
}

func ResourceEndpoint() string {
	return current.resources.Endpoint
}

func ResourceToken() string {
	return current.resources.Token
}
