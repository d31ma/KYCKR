export {};

declare global {
  type BehaviorJsonValue = null | boolean | number | string | BehaviorJsonValue[] | { [key: string]: BehaviorJsonValue };
  type BehaviorJsonObject = { [key: string]: BehaviorJsonValue };
  type BehaviorConstructor = new (...arguments_: never[]) => object;
  type BehaviorDeclaredConstructor = abstract new (...arguments_: never[]) => object;
  /** integer: a whole number. Use it for Settings fields that must not have a fraction, like `size: integer = 20`. */
  type integer = number;

  interface BehaviorExecution {
    readonly environment: 'tac' | 'yon';
    readonly partition: string;
    readonly signal: AbortSignal;
    readonly deadline: number;
  }

  interface BehaviorCreateOptions {
    partition: string;
    signal: AbortSignal;
    timeoutMs?: number;
    profiles?: string[];
    properties?: BehaviorJsonObject;
  }

  interface BehaviorCacheConfigOptions {
    name: string;
    ttlMs: number;
    maxBytes: number;
    maxEntries: number;
  }

  type BehaviorCacheResult = { hit: false } | {
    hit: true;
    value: BehaviorJsonValue;
    expiresAt: number;
  };

  interface BehaviorCacheWriteExecution extends BehaviorExecution {
    readonly name: string;
    readonly ttlMs: number;
    readonly maxBytes: number;
    readonly maxEntries: number;
    readonly expiresAt: number;
  }

  interface CacheAdapter {
    get(key: string, execution: BehaviorExecution): BehaviorCacheResult | Promise<BehaviorCacheResult>;
    set(key: string, value: BehaviorJsonValue, execution: BehaviorCacheWriteExecution): void | Promise<void>;
    delete(key: string, execution: BehaviorExecution): void | Promise<void>;
  }

  interface BehaviorPage {
    page: number;
    size: number;
    offset: number;
    sort: string[];
  }

  interface BehaviorPageInput {
    page?: number;
    size?: number;
    offset?: number;
    sort?: string[];
  }

  interface BehaviorPageableDefaultOptions {
    defaultSize: number;
    maxSize: number;
    sort: string[];
  }

  interface BehaviorMappingField {
    target: string;
    source?: string;
    constant?: string | number | boolean | null;
  }

  interface BehaviorMappingOptions {
    fields: readonly BehaviorMappingField[];
  }

  interface BehaviorRetryableOptions {
    maxRetries: number;
    delayMs?: number;
    multiplier?: number;
    maxDelayMs?: number;
    jitterMs?: number;
  }

  interface BehaviorConcurrencyLimitOptions {
    limit: number;
    policy?: 'block' | 'reject';
  }

  interface BehaviorTransactionalOptions {
    adapter: string;
  }

  interface BehaviorCacheMutationOptions {
    method: string;
  }

  interface BehaviorEntityOptions {
    /** The entity adapter that stores this class. In Tac, "indexeddb" keeps the rows in the browser's IndexedDB with no adapter code; any other name comes from the Setup's `entities`. */
    adapter: 'indexeddb' | (string & {});
    /** The partition field of an "indexeddb" Entity (ADR 0125). Every Store query must compare it with Equals. A JavaScript or TypeScript service reads one partition through the field's index; a WebAssembly or Dart service loads a partition with the repository's `load` before it reads it. */
    partition?: string;
  }

  interface BehaviorRepositoryOptions<Record = object> {
    fields: (keyof Record & string)[];
    defaultSize: number;
    maxSize: number;
    setup?: string;
  }
  type BehaviorQueryPredicate =
    | { field: string; operator: 'eq' | 'ne' | 'lt' | 'lte' | 'gt' | 'gte' | 'in'; argument: number }
    | { field: string; operator: 'isNull' | 'isNotNull' };
  interface BehaviorQueryOptions {
    operation: 'find' | 'count' | 'exists';
    where: BehaviorQueryPredicate[];
    orderBy: { field: string; direction: 'asc' | 'desc' }[];
  }
  interface BehaviorQueryPlan {
    readonly kind: 'find' | 'count' | 'exists';
    readonly where: readonly { readonly field: string; readonly operator: string; readonly value?: BehaviorJsonValue }[];
    readonly orderBy: readonly { readonly field: string; readonly direction: 'asc' | 'desc' }[];
    readonly page?: BehaviorPage;
  }
  interface BehaviorConfigurationPropertiesOptions {
    prefix: string;
    names?: Record<string, string>;
  }
  interface BehaviorConditionalOptions {
    name: string;
    havingValue: string;
    matchIfMissing: boolean;
  }
  interface BehaviorValueOptions {
    path: string;
    type?: 'string' | 'boolean' | 'integer' | 'number';
    default?: string | boolean | number;
    min?: number;
    max?: number;
  }
  interface BehaviorSizeOptions { min: number; max: number; }

  type BehaviorHttpMethod = 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE' | 'OPTIONS' | 'HEAD';
  interface BehaviorHttpExchangeOptions {
    client: string;
    method: BehaviorHttpMethod;
    path: string;
  }
  type BehaviorGatewayOptions =
    | { class: string; method?: string }
    | { command: [string, ...string[]] };

  interface BehaviorHttpInput {
    query?: Record<string, string | number | boolean>;
    headers?: Record<string, string>;
    body?: BehaviorJsonValue;
  }

  interface BehaviorHttpRequest {
    readonly method: BehaviorHttpMethod;
    readonly path: string;
    readonly query: Record<string, string | number | boolean>;
    readonly headers: Record<string, string>;
    readonly body?: BehaviorJsonValue;
    readonly redirect: 'error';
    readonly credentials: 'omit';
    readonly signal: AbortSignal;
    readonly deadline: number;
    readonly maxResponseBytes: 1048576;
  }

  interface HttpAdapter {
    exchange(request: BehaviorHttpRequest, execution: BehaviorExecution): BehaviorJsonValue | Promise<BehaviorJsonValue>;
  }

  interface BehaviorEntityIdentity {
    readonly entity: string;
    readonly table: string;
    readonly idField: string;
  }

  type BehaviorEntityCommand = BehaviorEntityIdentity & { readonly transaction?: string } & (
    | { readonly operation: 'find'; readonly page: BehaviorPage }
    | { readonly operation: 'save'; readonly value: BehaviorJsonObject }
    | { readonly operation: 'delete'; readonly id: string | number }
    | { readonly operation: 'query'; readonly query: BehaviorQueryPlan }
  );

  /** An AllOrNothing method first sends `begin`, which answers `{ transaction: "<id>" }`, then `commit` or `rollback` with that id. */
  type BehaviorTransactionCommand =
    | { readonly operation: 'transaction'; readonly action: 'begin' }
    | { readonly operation: 'transaction'; readonly action: 'commit' | 'rollback'; readonly transaction: string };

  interface EntityAdapter {
    execute(command: BehaviorEntityCommand | BehaviorTransactionCommand, execution: BehaviorExecution): BehaviorJsonValue | Promise<BehaviorJsonValue>;
  }

  interface BehaviorAuthorizationCall {
    readonly operation: 'cache:read' | 'cache:evict' | 'cache:put';
    readonly cache: string;
    readonly type: string;
    readonly method: string;
    readonly keyArguments: readonly BehaviorJsonValue[];
  }

  interface BehaviorConfiguration {
    caches?: Record<string, CacheAdapter>;
    http?: Record<string, HttpAdapter>;
    entities?: Record<string, EntityAdapter>;
    authorize?(call: BehaviorAuthorizationCall, execution: BehaviorExecution): boolean | Promise<boolean>;
    authorizeEntity?(command: BehaviorEntityIdentity & { readonly operation: 'query'; readonly query: BehaviorQueryPlan }, execution: BehaviorExecution): boolean | Promise<boolean>;
  }

  interface BehaviorConfigurationSource {
    configure(execution: BehaviorExecution): BehaviorConfiguration | Promise<BehaviorConfiguration>;
  }

  interface BehaviorRepository {
    find(page?: BehaviorPageInput): Promise<BehaviorJsonValue>;
    save(value: BehaviorJsonObject): Promise<BehaviorJsonValue>;
    delete(id: string | number): Promise<BehaviorJsonValue>;
  }

  interface BehaviorRestClient {
    get(path: string): BehaviorRestCall;
    post(path: string): BehaviorRestCall;
    put(path: string): BehaviorRestCall;
    patch(path: string): BehaviorRestCall;
    delete(path: string): BehaviorRestCall;
    head(path: string): BehaviorRestCall;
    options(path: string): BehaviorRestCall;
  }

  interface BehaviorRestCall {
    query(values: BehaviorJsonObject): BehaviorRestCall;
    header(name: string, value: string): BehaviorRestCall;
    body(value: BehaviorJsonValue): BehaviorRestCall;
    retrieve(): Promise<BehaviorJsonValue>;
  }

  interface BehaviorContext {
    repository(entity: BehaviorConstructor): BehaviorRepository;
    restClient(name: string): BehaviorRestClient;
    evict(instance: object, method: string, arguments_?: readonly BehaviorJsonValue[]): Promise<void>;
    dispose(): void;
  }

  type BehaviorConstructionFields<Value> = Partial<{
    [Key in keyof Value as Value[Key] extends (...arguments_: never[]) => unknown ? never : Key]: Value[Key]
  }> & { behaviors?: BehaviorContext };

  /** BehaviorError: the error a behavior call fails with. An HTTP client call that gets an error status has the code "HTTP_STATUS", the status number and, for a JSON error answer, the body. */
  interface BehaviorError extends Error {
    readonly name: 'BehaviorError';
    readonly code: string;
    readonly path: string | null;
    readonly status?: number;
    readonly body?: BehaviorJsonValue;
  }

  /** BrokenRule: one broken @Check rule of a CheckRejected error, such as { field: "name", rule: "NotEmpty" }. */
  class BrokenRule {
    readonly field: string;
    readonly rule: string;
  }

  /** YonBuiltInError: the base of the errors Tachyon answers itself. A @HandlesError method for one of them shapes the body; Tachyon keeps the status. */
  class YonBuiltInError extends Error {
    readonly status: number;
    /** reference: the request id, the same value as the x-tachyon-request-id header. */
    readonly reference: string;
  }

  /** NotSignedIn: a @SignedIn or @Allow route was called without an identity. Tachyon answers 401. */
  class NotSignedIn extends YonBuiltInError {}

  /** RoleMissing: the caller is signed in but has none of the route's roles. Tachyon answers 403. */
  class RoleMissing extends YonBuiltInError {}

  /** IdentityCheckFailed: the @IdentityProvider failed. Tachyon answers 500. The provider's error never reaches the handler. */
  class IdentityCheckFailed extends YonBuiltInError {}

  /** RequestRejected: a path, query, header, cookie or body value is missing, has the wrong type, or the body is not valid JSON. Tachyon answers 400. */
  class RequestRejected extends YonBuiltInError {
    /** part: "path", "query", "header", "cookie" or "body". */
    readonly part: string;
    /** field: the parameter name, or "" for the whole body. */
    readonly field: string;
  }

  /** BodyTooLarge: the request body is larger than the server's limit. Tachyon answers 413. */
  class BodyTooLarge extends YonBuiltInError {
    readonly limitBytes: number;
  }

  /** CheckRejected: a @Check argument breaks @Checked rules. Tachyon answers 422. */
  class CheckRejected extends YonBuiltInError {
    /** violations: the broken rules, sorted, at most 32. */
    readonly violations: BrokenRule[];
    /** truncated: true when more rules were broken than violations lists. */
    readonly truncated: boolean;
  }

  /** UnexpectedError: the route could not answer: an error no other method takes, an error inside an error handler, or a crash. Tachyon answers 500. */
  class UnexpectedError extends YonBuiltInError {}

  interface BehaviorFactory {
    create(configuration: BehaviorConfigurationSource, options: BehaviorCreateOptions): Promise<BehaviorContext>;
    construct<Value extends BehaviorConstructor>(type: Value, values: BehaviorConstructionFields<InstanceType<Value>>): InstanceType<Value>;
    properties(type: BehaviorConstructor, values: BehaviorJsonObject): BehaviorJsonObject;
    values(type: BehaviorConstructor, application: BehaviorJsonObject): BehaviorJsonObject;
    validate(type: BehaviorConstructor, value: unknown): BehaviorJsonObject;
    /** errorStatus: the status number (400 to 599) of an HTTP_STATUS error, or 0 for any other value. */
    errorStatus(error: unknown): number;
    /** errorBody: a copy of the JSON body of an HTTP_STATUS error as the model type, or null when the value is not an HTTP_STATUS error or has no body. TypeScript checks the model type; the runtime does not check its shape. */
    errorBody<Model = BehaviorJsonValue>(error: unknown): Model | null;
    /** httpError: an HTTP_STATUS error with this status and JSON body, for a Setup or TestSetup http adapter to throw. */
    httpError(status: number, body?: BehaviorJsonValue): BehaviorError;
  }

  const Behaviors: BehaviorFactory;

  interface BehaviorClassAnnotation {
    <Value extends BehaviorConstructor>(value: Value, context: ClassDecoratorContext<Value>): void;
    <Value extends BehaviorConstructor>(value: Value): void;
    <Value extends BehaviorDeclaredConstructor>(value: Value): void;
  }

  interface BehaviorConfigurationAnnotation {
    <Value extends BehaviorConstructor & BehaviorConfigurationSource>(value: Value, context: ClassDecoratorContext<Value>): void;
    <Value extends BehaviorConstructor & BehaviorConfigurationSource>(value: Value): void;
  }

  interface BehaviorRequiredArgsAnnotation<Fields extends string> {
    <Value extends BehaviorConstructor>(
      value: Value & (Exclude<Fields, keyof InstanceType<Value>> extends never ? unknown : never),
      context: ClassDecoratorContext<Value>,
    ): void;
    <Value extends BehaviorConstructor>(value: Value & (Exclude<Fields, keyof InstanceType<Value>> extends never ? unknown : never)): void;
  }

  interface BehaviorMethodAnnotation {
    <Owner, Arguments extends unknown[], Result>(value: (this: Owner, ...arguments_: Arguments) => Result, context: ClassMethodDecoratorContext<Owner, (this: Owner, ...arguments_: Arguments) => Result>): void;
    <Value>(target: object, propertyKey: string | symbol, descriptor: TypedPropertyDescriptor<Value>): void;
  }

  interface BehaviorErrorMethodAnnotation {
    <Owner, ErrorType extends Error, Request extends [] | [unknown], Result>(value: (this: Owner, error: ErrorType, ...request: Request) => Result, context: ClassMethodDecoratorContext<Owner, (this: Owner, error: ErrorType, ...request: Request) => Result>): void;
    <Owner, ErrorType extends Error, Request extends [] | [unknown], Result>(target: object, propertyKey: string | symbol, descriptor: TypedPropertyDescriptor<(this: Owner, error: ErrorType, ...request: Request) => Result>): void;
  }

  interface BehaviorAsyncMethodAnnotation {
    <Owner, Arguments extends unknown[], Result extends BehaviorJsonValue>(value: (this: Owner, ...arguments_: Arguments) => Promise<Result>, context: ClassMethodDecoratorContext<Owner, (this: Owner, ...arguments_: Arguments) => Promise<Result>>): void;
    <Owner, Arguments extends unknown[], Result extends BehaviorJsonValue>(target: object, propertyKey: string | symbol, descriptor: TypedPropertyDescriptor<(this: Owner, ...arguments_: Arguments) => Promise<Result>>): void;
  }

  /** A request method: leave its body empty, because Tachyon writes it. An empty body returns nothing to TypeScript, so declare the answer as `Promise<Hello | void>`. */
  interface BehaviorRequestMethodAnnotation {
    <Owner, Arguments extends unknown[], Result extends BehaviorJsonValue | void>(value: (this: Owner, ...arguments_: Arguments) => Promise<Result>, context: ClassMethodDecoratorContext<Owner, (this: Owner, ...arguments_: Arguments) => Promise<Result>>): void;
    <Owner, Arguments extends unknown[], Result extends BehaviorJsonValue | void>(target: object, propertyKey: string | symbol, descriptor: TypedPropertyDescriptor<(this: Owner, ...arguments_: Arguments) => Promise<Result>>): void;
  }

  /** A cache annotation: on a service method the answer is JSON; on an HTTPClient request method, whose body Tachyon writes, declare `Promise<Hello | void>`. */
  interface BehaviorCacheMethodAnnotation {
    <Owner, Arguments extends unknown[], Result extends BehaviorJsonValue | void>(value: (this: Owner, ...arguments_: Arguments) => Promise<Result>, context: ClassMethodDecoratorContext<Owner, (this: Owner, ...arguments_: Arguments) => Promise<Result>>): void;
    <Owner, Arguments extends unknown[], Result extends BehaviorJsonValue | void>(target: object, propertyKey: string | symbol, descriptor: TypedPropertyDescriptor<(this: Owner, ...arguments_: Arguments) => Promise<Result>>): void;
  }

  interface BehaviorPromiseMethodAnnotation {
    <Owner, Arguments extends unknown[], Result>(value: (this: Owner, ...arguments_: Arguments) => Promise<Result>, context: ClassMethodDecoratorContext<Owner, (this: Owner, ...arguments_: Arguments) => Promise<Result>>): void;
    <Owner, Arguments extends unknown[], Result>(target: object, propertyKey: string | symbol, descriptor: TypedPropertyDescriptor<(this: Owner, ...arguments_: Arguments) => Promise<Result>>): void;
  }

  interface BehaviorStreamRouteAnnotation {
    <Owner, Arguments extends unknown[], Result extends Iterable<unknown> | AsyncIterable<unknown>>(value: (this: Owner, ...arguments_: Arguments) => Result, context: ClassMethodDecoratorContext<Owner, (this: Owner, ...arguments_: Arguments) => Result>): void;
    <Owner, Arguments extends unknown[], Result extends Iterable<unknown> | AsyncIterable<unknown>>(target: object, propertyKey: string | symbol, descriptor: TypedPropertyDescriptor<(this: Owner, ...arguments_: Arguments) => Result>): void;
  }

  interface BehaviorStreamRequestAnnotation {
    <Owner, Message extends object, Result extends void | Promise<void>>(value: (this: Owner, message: Message) => Result, context: ClassMethodDecoratorContext<Owner, (this: Owner, message: Message) => Result>): void;
    <Owner, Message extends object, Result extends void | Promise<void>>(target: object, propertyKey: string | symbol, descriptor: TypedPropertyDescriptor<(this: Owner, message: Message) => Result>): void;
  }

  interface BehaviorSocketSessionAnnotation {
    <Owner, Result extends void | Promise<void>>(value: (this: Owner, session: SocketSession) => Result, context: ClassMethodDecoratorContext<Owner, (this: Owner, session: SocketSession) => Result>): void;
    <Owner, Result extends void | Promise<void>>(value: (this: Owner) => Result, context: ClassMethodDecoratorContext<Owner, (this: Owner) => Result>): void;
    <Owner, Result extends void | Promise<void>>(target: object, propertyKey: string | symbol, descriptor: TypedPropertyDescriptor<(this: Owner, session: SocketSession) => Result>): void;
    <Owner, Result extends void | Promise<void>>(target: object, propertyKey: string | symbol, descriptor: TypedPropertyDescriptor<(this: Owner) => Result>): void;
  }

  interface BehaviorSocketMessageAnnotation {
    <Owner, Message extends object, Result extends void | Promise<void>>(value: (this: Owner, session: SocketSession, message: Message) => Result, context: ClassMethodDecoratorContext<Owner, (this: Owner, session: SocketSession, message: Message) => Result>): void;
    <Owner, Message extends object, Result extends void | Promise<void>>(target: object, propertyKey: string | symbol, descriptor: TypedPropertyDescriptor<(this: Owner, session: SocketSession, message: Message) => Result>): void;
  }

  interface BehaviorSocketErrorAnnotation {
    <Owner, Result extends void | Promise<void>>(value: (this: Owner, session: SocketSession, error: unknown) => Result, context: ClassMethodDecoratorContext<Owner, (this: Owner, session: SocketSession, error: unknown) => Result>): void;
    <Owner, Result extends void | Promise<void>>(value: (this: Owner, session: SocketSession) => Result, context: ClassMethodDecoratorContext<Owner, (this: Owner, session: SocketSession) => Result>): void;
    <Owner, Result extends void | Promise<void>>(value: (this: Owner) => Result, context: ClassMethodDecoratorContext<Owner, (this: Owner) => Result>): void;
    <Owner, Result extends void | Promise<void>>(target: object, propertyKey: string | symbol, descriptor: TypedPropertyDescriptor<(this: Owner, session: SocketSession, error: unknown) => Result>): void;
    <Owner, Result extends void | Promise<void>>(target: object, propertyKey: string | symbol, descriptor: TypedPropertyDescriptor<(this: Owner, session: SocketSession) => Result>): void;
    <Owner, Result extends void | Promise<void>>(target: object, propertyKey: string | symbol, descriptor: TypedPropertyDescriptor<(this: Owner) => Result>): void;
  }

  /** One browser that has a @SocketRoute open. Jakarta calls this a Session. */
  interface SocketPeer {
    /** The id of this connection. */
    readonly id: string;
    /** Sends a model value to this browser as JSON text. */
    send(message: object): Promise<void>;
  }

  /** The connection that a @SocketRoute method answers. */
  interface SocketSession extends SocketPeer {
    /** Closes this connection. OnClose runs next. */
    close(): Promise<void>;
    /** Returns every open connection of the same path, this one too, like Jakarta's getOpenSessions(). */
    openSessions(): Promise<SocketPeer[]>;
  }

  /** The type of the send method that @SocketRequest adds to its client: write `declare send: SocketSend<ChatMessage>` in the class. */
  type SocketSend<Message extends object> = (message: Message) => Promise<void>;

  interface BehaviorFieldAnnotation {
    <Owner, Value>(value: undefined, context: ClassFieldDecoratorContext<Owner, Value>): void;
    (target: object, propertyKey: string | symbol, descriptor?: undefined): void;
  }

  class ApplicationEventPublisher {
    /** Sends a model value to every listener whose parameter has the same model type. The event name is the name of the value's declared model type, so declare the value with a model type (`const placed: OrderPlaced = {...}`) or write `publishEvent(value satisfies OrderPlaced)`. Pass `true` as the second argument to keep the value for listeners that ask to replay it. */
    publishEvent<Model extends object>(event: Model, retain?: boolean): void;
  }
  /** Options of OnEvent. The event is the model type of the listener's one parameter, so there is no event name here. */
  interface ApplicationEventListenerOptions {
    /** Delivers the kept value of this model, if one was published with `retain`, when the listener starts. */
    replay?: boolean;
    /** A short expression over `value` (the payload) and `event` (the model name), such as `"value.total >= 10"`. The listener runs only when it is true. */
    condition?: string;
    /** A short name for the listener. */
    id?: string;
    /** Removed (ADR 0055): the model type of the payload parameter is the event. Run `ty migrate fix --write`. */
    event?: never;
    /** Removed (ADR 0055): write one OnEvent method per model. */
    events?: never;
  }
  interface ApplicationLifecycleAnnotation {
    <Owner, Result extends void | Promise<void>>(value: (this: Owner) => Result, context: ClassMethodDecoratorContext<Owner, (this: Owner) => Result>): void;
    <Owner, Result extends void | Promise<void>>(target: object, propertyKey: string | symbol, descriptor: TypedPropertyDescriptor<(this: Owner) => Result>): void;
  }
  type ApplicationEventReturn = void | object | readonly object[];
  interface ApplicationEventListenerAnnotation {
    <Owner, Payload extends object, Result extends ApplicationEventReturn | Promise<ApplicationEventReturn>>(value: (this: Owner, payload: Payload) => Result, context: ClassMethodDecoratorContext<Owner, (this: Owner, payload: Payload) => Result>): void;
    <Owner, Payload extends object, Result extends ApplicationEventReturn | Promise<ApplicationEventReturn>>(target: object, propertyKey: string | symbol, descriptor: TypedPropertyDescriptor<(this: Owner, payload: Payload) => Result>): void;
  }
  interface TacResourceLoader { precache(urls: string[]): Promise<void>; clearAssetCache(): Promise<void>; }
  interface TacTaskScheduler { render(): Promise<void>; }
  /** Clock: the time of the browser, written once in the page (ADR 0065). */
  interface Clock { now(): number; monotonic(): number; timeZone(): string; }
  /** SecureRandom: random values from `crypto.getRandomValues` (ADR 0065). `bytes` takes 0 to 65,536. */
  interface SecureRandom { bytes(count: number): number[]; uuid(): string; }
  /** Connectivity: whether the browser is online. Listen for `ConnectivityChanged` to hear changes (ADR 0065). */
  interface Connectivity { online(): boolean; }
  /** PageVisibility: whether the page is shown. Listen for `VisibilityChanged` to hear changes (ADR 0065). */
  interface PageVisibility { visible(): boolean; }
  /** Preferences: the color scheme, the motion setting and the language of the browser. Listen for `PreferencesChanged` to hear changes (ADR 0065). */
  interface Preferences { scheme(): 'light' | 'dark'; motion(): 'reduce' | 'no-preference'; language(): string; }
  /** PreferenceStrings: reads and writes short raw strings in browser `localStorage`. Grant "preferenceStrings" in tac.browserApis. `read` returns `null` for a missing key or a refused or failed call; `write` returns `false` for a refused or failed call. */
  interface PreferenceStrings { read(key: string): string | null; write(key: string, value: string): boolean; }
  interface DocumentTitle { set(title: string): void; }
  /** Clipboard: copies and reads text (ADR 0065). Grant "clipboard" in tac.browserApis and call it from a click or key handler. `readText` answers with a `ClipboardTextRead` event; a failure sends `BrowserCallFailed`. */
  interface TacClipboard { writeText(text: string): null; readText(): null; }
  /** Share: opens the share sheet of the device (ADR 0065). Grant "share" in tac.browserApis and call it from a click or key handler. Answers with `ShareFinished` or `BrowserCallFailed`. */
  interface TacShare { open(title: string, text: string, url: string): null; }
  /** Files: picks, holds, reads and uploads files (ADR 0116). Grant "files" in tac.browserApis; call `pick` from a click or key handler. `upload` returns the upload id and goes only to a path on the page's origin or to an https host in tac.outgoing.hosts; `headers` is one `name: value` per line. */
  interface TacFiles { pick(accept: string, multiple: boolean): null; read(id: string, offset: number, count: number): null; release(id: string): null; upload(id: string, method: string, url: string, headers: string): string; cancel(upload: string): null; }
  /** Notifications: asks for permission and shows notifications (ADR 0065). Grant "notifications" in tac.browserApis. `requestPermission` needs a click or key handler and answers with `NotificationPermissionChanged`. */
  interface TacNotifications { permission(): NotificationPermission; requestPermission(): null; show(title: string, body: string): null; }
  /** Geolocation: the position of the device (ADR 0065). Grant "geolocation" in tac.browserApis. `currentPosition` answers with `PositionFound` or `BrowserCallFailed`. */
  interface TacGeolocation { currentPosition(): null; }
  /** Push: Web Push subscriptions (ADR 0118). Grant "push" in tac.browserApis. `subscribe` takes the base64url VAPID public key of the server, needs a click or key handler, asks for notification permission, and answers with `PushSubscribed`. `subscription` answers with `PushSubscribed`, or `PushUnsubscribed` with an empty endpoint when there is none. `unsubscribe` answers with `PushUnsubscribed`. A failure after the start sends `BrowserCallFailed`. `supported` answers false in a native app, an insecure page or a browser without the Push API. */
  interface TacPush { supported(): boolean; subscribe(applicationServerKey: string): null; subscription(): null; unsubscribe(): null; }
  /** StorageSpace: the storage this origin uses and may use (ADR 0123). `estimate` needs no grant and answers with `StorageEstimated`. `persist` asks the browser to keep this origin's storage when the device runs low; grant "persistentStorage" in tac.browserApis; it answers with `StoragePersisted`. A native app answers from the operating system: `persisted` is true and `quota` is the free disk space. A failure sends `BrowserCallFailed`. */
  interface TacStorageSpace { estimate(): null; persist(): null; }
  /** Passkeys: create and use passkeys with the browser's WebAuthn (ADR 0126). Grant "passkeys" in tac.browserApis. Options and credentials are WebAuthn JSON text: `create` takes PublicKeyCredentialCreationOptionsJSON and answers with `PasskeyCreated`; `get` takes PublicKeyCredentialRequestOptionsJSON and answers with `PasskeyAsserted`; both need a click or key handler. `offer` starts a conditional request for an input with autocomplete="username webauthn" and answers with `PasskeyAsserted` when the person picks a passkey. `check` answers with `PasskeySupport`. `cancel` stops a pending call and sends nothing. A failure sends `PasskeyFailed`. `supported` needs no grant and answers false in a native app or an insecure page. `prfKey` is "" or a Crypto key name of 1 to 57 characters (grant "crypto" too): the PRF results become Crypto `derive` keys of that name and of that name with ".second", kept only in this page, and the raw PRF bytes never reach the service or credentialJson (ADR 0126 amendment). */
  interface TacPasskeys { supported(): boolean; check(): null; create(optionsJson: string, prfKey: string): null; get(optionsJson: string, prfKey: string): null; offer(optionsJson: string, prfKey: string): null; cancel(): null; }
  /** Peers: device-to-device connections with the browser's WebRTC data channels (ADR 0140). Grant "peers" in tac.browserApis; STUN and TURN servers come only from tac.peers.iceServers. `open` answers a connection id; the app carries the descriptions and candidates over its own server: `offer` and `answer` send `PeerDescription`, local candidates arrive as `PeerCandidate`, `accept` takes the answer and `addCandidate` the other side's candidates. `openChannel` answers a channel id and sends `PeerChannelOpened` when it is open. `send` takes base64url bytes (at most 32768) and answers false when more than 1 MiB waits; then wait for `PeerChannelReady`. Messages arrive as `PeerMessage`. A failure after a call sends `PeerFailed`. `supported` needs no grant. */
  interface TacPeers { supported(): boolean; open(username: string, credential: string): string; offer(connection: string): null; answer(connection: string, offerSdp: string): null; accept(connection: string, answerSdp: string): null; addCandidate(connection: string, candidateJson: string): null; restart(connection: string): null; openChannel(connection: string, label: string, ordered: boolean): string; send(connection: string, channel: string, data: string): boolean; closeChannel(connection: string, channel: string): null; close(connection: string): null; }
  /** Media: capture the microphone, the camera and the screen (ADR 0129). Grant "microphone", "camera" or "screen" in tac.browserApis; `captureMicrophone` needs "microphone", `captureCamera` needs "camera", and `captureScreen` needs "screen" and a click or key handler. `supported` answers at once for capture, screen, send, simulcast, frames, speakers or background, and answers false on a page that grants no media API. `devices` lists microphone, camera or speaker devices with `MediaDeviceFound`. `chooseSpeaker` answers with `MediaSpeakerChosen`. A capture call answers with `MediaTrackStarted`; `quality` is low, medium or high. `stopTrack` answers with `MediaTrackEnded`. `mute` acts at once. useFrameKey, sendFrameKey and forgetFrameKey manage SFrame frame keys (answer MediaFrameKeyReady; a missing or bad key sends MediaFrameKeyMissing or MediaFrameRejected), and encryptFrames turns frame encryption on or off for a Peers connection. `callActive` starts or stops call audio on phones (the iOS audio session, the Android foreground service) and answers `MediaCallActive`; on the web and computers it only answers. `send` sends a local track on a Peers connection (answers `MediaSending`, then Peers asks for a new offer with `PeerNegotiationNeeded`; `simulcast` sends video in three sizes), `replace` swaps the track a connection sends, `unsend` stops sending it; remote tracks arrive as `MediaTrackArrived` named `<connection>.<mid>` and play or show at once; `stats` answers one `MediaStats` per track; `speaking(true)` sends `MediaSpeaking` and `MediaLoudest`; `resumeAudio` restarts remote audio that the browser blocked (`MediaAudioBlocked`), from a click. A failure sends `MediaFailed`. */
  interface TacMedia { supported(feature: string): boolean; devices(request: string): null; chooseSpeaker(device: string): null; captureMicrophone(track: string, device: string, processing: boolean): null; captureCamera(track: string, device: string, quality: string): null; captureScreen(track: string, withAudio: boolean): null; stopTrack(track: string): null; mute(track: string, muted: boolean): null; useFrameKey(keyId: number, key: string): null; sendFrameKey(keyId: number): null; forgetFrameKey(keyId: number): null; encryptFrames(connection: string, on: boolean): null; callActive(on: boolean, title: string): null; send(connection: string, track: string, stream: string, simulcast: boolean): null; replace(connection: string, track: string, withTrack: string): null; unsend(connection: string, track: string): null; stats(request: string, connection: string): null; speaking(on: boolean): null; resumeAudio(): null; }
  /** Recorder: record microphone, camera and screen tracks from Media into one file (ADR NNNN). Grant "files" and "microphone", "camera" or "screen" in tac.browserApis. `start` needs a click or key handler; `audioTracks` names Media tracks separated by spaces, `videoTrack` may be empty, and `format` is mp4, webm or empty for the best one this browser has. `start` answers `RecordingStarted` with the file name it saves to. `addAudio` and `removeAudio` change the mixed audio, and `showVideo` changes the shown video track while recording. `pause` answers `RecordingPaused`, `resume` answers `RecordingResumed`, and `RecordingProgress` arrives while recording. `stop` saves the file and answers `RecordingStopped`. A failure sends `RecordingFailed`. `supported` needs no grant. */
  interface TacRecorder { supported(): boolean; start(recording: string, audioTracks: string, videoTrack: string, fileName: string, format: string): null; addAudio(recording: string, track: string): null; removeAudio(recording: string, track: string): null; showVideo(recording: string, track: string): null; pause(recording: string): null; resume(recording: string): null; stop(recording: string): null; }
  /** CodeScanner: reads one QR code with the device camera (ADR 0130). Grant "camera" in tac.browserApis; give the reason in tac.application.permissions.camera. `scan` needs a click or key handler: it shows a camera view that Tachyon draws, closes it after one QR code, and answers with `CodeScanned` or `ScanFailed`. `cancel` closes an open scan, which answers `ScanFailed` with reason cancelled. `supported` is false where no camera can open. The app never receives camera frames. */
  interface TacCodeScanner { supported(): boolean; scan(): null; cancel(): null; }
  /** Crypto: sign, agree, derive and encrypt with keys that stay on the device (ADR 0132). Grant "crypto" in tac.browserApis. Keys are names the service picks (1 to 64 letters, digits, dots, dashes or underscores); no call returns a private or secret key. Bytes are base64url text without padding, at most 32768 bytes per argument (`sealed` may be 29 bytes longer). `algorithm` is "x25519" or "ed25519"; `use` is "encrypt" (AES-256-GCM) or "derive" (HKDF-SHA-256); `keep` stores the key on the device. Every call except `supported` returns a request id at once, and the answer event carries it as `request`. A later failure sends `CryptoFailed`. `supported` needs no grant. */
  interface TacCrypto { supported(): boolean; check(): string; makeKeyPair(key: string, algorithm: string, keep: boolean): string; publicKey(key: string): string; sign(key: string, data: string): string; verify(publicKey: string, data: string, signature: string): string; agree(key: string, peerPublicKey: string, salt: string, info: string, newKey: string, use: string, keep: boolean): string; deriveKey(fromKey: string, salt: string, info: string, newKey: string, use: string, keep: boolean): string; importKey(newKey: string, secret: string, use: string, keep: boolean): string; fromCode(newKey: string, code: string, salt: string, use: string, keep: boolean): string; encrypt(key: string, data: string, aad: string): string; decrypt(key: string, sealed: string, aad: string): string; hkdf(input: string, salt: string, info: string, length: number): string; hash(data: string): string; forget(key: string): string; forgetAll(): string; }
  /** Blobs: keeps binary values, such as attachments, in the page's IndexedDB under app keys, with a quota from tac.storage.blobs (ADR 0134). Grant "blobs" in tac.browserApis. A key is 1 to 512 bytes of text with no control character and no "..". `saveHeld` keeps a file that Files holds; `download` keeps the body of a GET from the page's origin or an https host in tac.outgoing.hosts; both answer with `BlobSaved`. `list` sends one `BlobFound` per blob whose key starts with the prefix, then `BlobsListed`. `read` answers with `BlobChunkRead` (at most 32768 bytes). `remove` answers with `BlobRemoved`. `open` makes a page URL for a view and answers with `BlobOpened`; `url` returns that URL at once, or empty; `close` ends it. `upload` returns the upload id and answers with `BlobUploaded`; `cancel` stops it. A failure sends `BlobFailed`. Tachyon never removes a blob by itself. */
  interface TacBlobs { saveHeld(fileId: string, key: string): null; download(url: string, key: string, headers: string): null; list(prefix: string): null; read(key: string, offset: number, count: number): null; remove(key: string): null; url(key: string): string; open(key: string): null; close(key: string): null; upload(key: string, method: string, url: string, headers: string): string; cancel(upload: string): null; }
  /** Locks: named locks that only one tab of this origin holds at a time, with the browser's Web Locks (ADR 0141). Grant "locks" in tac.browserApis. `request` answers with `LockGranted` when this tab holds the lock; `release` frees it, or stops a request that still waits and sends nothing. Closing the tab frees its locks. Where the page has no Web Locks (the macOS and iOS app scheme, a plain http page), every lock is granted at once. A bad name is an error at the call. */
  interface TacLocks { request(name: string): null; release(name: string): null; }
  /** FilePickerResult: the status of a native file-picker call (ADR 0089), with an optional opaque handle, basename or UTF-8 text. Failure results expose no host path. */
  interface TacFilePickerResult { status: 'available' | 'selected' | 'cancelled' | 'read' | 'released' | 'denied' | 'unsupported' | 'unavailable' | 'invalid' | 'disposed' | 'tooLarge'; handle?: string; name?: string; text?: string; }
  /** FilePicker: selects one native file and reads UTF-8 text up to 65,536 bytes (ADR 0089). Grant "filePicker" in tac.nativeCapabilities. Handles belong to the owner, and `release` ends access. Picker calls in a browser tab answer `unsupported`. */
  interface TacFilePicker { available(): boolean; open(options?: { multiple?: false; types?: ('text/plain' | 'application/json')[] }): Promise<TacFilePickerResult>; readText(handle: string): Promise<TacFilePickerResult>; release(handle: string): Promise<TacFilePickerResult>; }
  /** WindowControls: the controls of the native app window (ADR 0087). Grant them in tac.application.window.controls. `granted` answers false in a browser tab; a call to a control that is not granted throws. */
  interface TacWindowControls { granted(control: 'close' | 'fullscreen' | 'maximize' | 'minimize' | 'resize' | 'title'): boolean; minimize(): null; maximize(): null; fullscreen(): null; close(): null; resize(width: number, height: number): null; setTitle(text: string): null; }
  /** Focus: moves focus to an element, traps Tab inside a container such as a dialog, and returns focus on release (ADR 0115). Name elements with `data-focus="name"` in the service's own views. Each call waits for the next render; a failure after the call answers with `BrowserCallFailed`. */
  interface Focus { move(target: string): null; trap(container: string): null; release(): null; }
  /** ApplicationStateChanged: a built-in event model. The app went to the `background` or came back to the `foreground`. Native hosts send it; a browser tab sends it when the tab is hidden or shown (ADR 0028). */
  interface ApplicationStateChanged { state: 'background' | 'foreground'; }
  /** ConnectivityChanged: a built-in event model. The page publishes it when the browser goes online or offline (ADR 0065). */
  interface ConnectivityChanged { online: boolean; }
  /** VisibilityChanged: a built-in event model. The page publishes it when the page is shown or hidden (ADR 0065). */
  interface VisibilityChanged { visible: boolean; }
  /** PreferencesChanged: a built-in event model. The page publishes it when the color scheme, the motion setting or the language changes (ADR 0065). */
  interface PreferencesChanged { scheme: 'light' | 'dark'; motion: 'reduce' | 'no-preference'; language: string; }
  /** ClipboardTextRead: a built-in event model with the text that `Clipboard.readText` read (ADR 0065). */
  interface ClipboardTextRead { text: string; }
  /** ShareFinished: a built-in event model. The share sheet closed after sharing (ADR 0065). */
  interface ShareFinished {}
  /** NotificationPermissionChanged: a built-in event model with the answer to `Notifications.requestPermission` (ADR 0065). */
  interface NotificationPermissionChanged { permission: NotificationPermission; }
  /** PositionFound: a built-in event model with the position that `Geolocation.currentPosition` found (ADR 0065). */
  interface PositionFound { latitude: number; longitude: number; accuracy: number; timestamp: number; }
  /** PushSubscribed: a built-in event model with the Web Push subscription the server needs to send messages (ADR 0118). `p256dh` and `auth` are base64url keys; `expirationTime` is milliseconds since 1970, or 0 when it has none. */
  interface PushSubscribed { endpoint: string; p256dh: string; auth: string; expirationTime: number; }
  /** PushUnsubscribed: a built-in event model. The page has no Web Push subscription; `endpoint` is the one that ended, or empty (ADR 0118). */
  interface PushUnsubscribed { endpoint: string; }
  /** PushReceived: a built-in event model. A Web Push message arrived while this page was open, so the app can sync (ADR 0118). `tag` and `data` are the message's `tag` and `data` members as text (a JSON value becomes its JSON text), or empty; `path` is the same-origin path the notification opens. The notification is still shown. */
  interface PushReceived { tag: string; path: string; data: string; }
  /** StorageEstimated: a built-in event model with the bytes this origin uses, the bytes it may use, and whether the browser keeps its storage when the device runs low (ADR 0123). An insecure web page answers 0 for `quota` and false for `persisted`. */
  interface StorageEstimated { usage: number; quota: number; persisted: boolean; }
  /** StoragePersisted: a built-in event model. `persisted` is true when the browser or the native app keeps this origin's storage when the device runs low (ADR 0123). */
  interface StoragePersisted { persisted: boolean; }
  /** StorePartitionLoaded: a built-in event model. The rows of one partition of a Store table are in memory, sent to the caller of the repository's `load` (ADR 0125). `partition` is the partition value as text; `rows` is how many rows it holds. */
  interface StorePartitionLoaded { table: string; partition: string; rows: number; }
  /** StorePartitionFailed: a built-in event model. One partition of a Store table could not load, for example because it holds more than 10000 rows (ADR 0125). */
  interface StorePartitionFailed { table: string; partition: string; reason: string; }
  /** StoreWriteFailed: a built-in event model. A Store write that a WebAssembly or Dart service made did not reach IndexedDB, for example because the storage quota is full (ADR 0125). */
  interface StoreWriteFailed { table: string; reason: string; }
  /** StoreChanged: a built-in event model. Another tab of this origin changed rows of a Store table; this tab already read them again (ADR 0141). `partition` is the changed partition as text, or empty for a table without partitions. */
  interface StoreChanged { table: string; partition: string; }
  /** LockGranted: a built-in event model. This tab holds the named lock until it calls `release` or closes (ADR 0141). */
  interface LockGranted { name: string; }
  /** PasskeySupport: a built-in event model. `platform` is true when a platform authenticator (Touch ID, Face ID, Windows Hello, the Android lock screen) is ready; `conditional` is true when the page can offer passkeys in autofill (ADR 0126). */
  interface PasskeySupport { platform: boolean; conditional: boolean; }
  /** PasskeyCreated: a built-in event model. `credentialJson` is the new credential as WebAuthn RegistrationResponseJSON text, for the server to check; `prfKey` and `prfSecondKey` name the Crypto keys made from the PRF results, or are "" (ADR 0126). */
  interface PasskeyCreated { credentialJson: string; prfKey: string; prfSecondKey: string; }
  /** PasskeyAsserted: a built-in event model. `credentialJson` is the assertion as WebAuthn AuthenticationResponseJSON text, for the server to check; `conditional` is true when it came from an `offer`; `prfKey` and `prfSecondKey` name the Crypto keys made from the PRF results, or are "" (ADR 0126). */
  interface PasskeyAsserted { credentialJson: string; conditional: boolean; prfKey: string; prfSecondKey: string; }
  /** PasskeyFailed: a built-in event model. `reason` is one of cancelled, exists, unsupported, refused, busy, invalid, keyExists or failed; `message` is a fixed text for the reason with the browser's error name (ADR 0126). */
  interface PasskeyFailed { call: string; reason: string; message: string; }
  /** PeerDescription: a built-in event model. `sdp` is this side's offer or answer (`kind`), for the app to send to the other side (ADR 0140). */
  interface PeerDescription { connection: string; kind: string; sdp: string; }
  /** PeerCandidate: a built-in event model. `candidateJson` is one local ICE candidate for the other side's `addCandidate`; an empty text means there are no more (ADR 0140). */
  interface PeerCandidate { connection: string; candidateJson: string; }
  /** PeerState: a built-in event model. `state` is new, connecting, connected, disconnected, failed or closed (ADR 0140). */
  interface PeerState { connection: string; state: string; }
  /** PeerNegotiationNeeded: a built-in event model. The connection changed (its first channel, or later a media track) and the app should send a new offer with `offer` (ADR 0140). */
  interface PeerNegotiationNeeded { connection: string; }
  /** PeerChannelOpened: a built-in event model. A data channel is open; `remote` is true when the other side opened it (ADR 0140). */
  interface PeerChannelOpened { connection: string; channel: string; label: string; ordered: boolean; remote: boolean; }
  /** PeerChannelReady: a built-in event model. The waiting bytes of a channel fell below 256 KiB after `send` answered false (ADR 0140). */
  interface PeerChannelReady { connection: string; channel: string; }
  /** PeerMessage: a built-in event model with the base64url `data` of one message from the other side (ADR 0140). */
  interface PeerMessage { connection: string; channel: string; data: string; }
  /** PeerChannelClosed: a built-in event model. A data channel closed (ADR 0140). */
  interface PeerChannelClosed { connection: string; channel: string; }
  /** PeerFailed: a built-in event model. `reason` is invalid, tooLarge or failed; `message` is a fixed text for the reason (ADR 0140). */
  interface PeerFailed { connection: string; call: string; reason: string; message: string; }
  /** MediaDeviceFound: a built-in event model, one per device that `devices` found. `kind` is microphone, camera or speaker; `count` is 0 when there is no device (ADR 0129). */
  interface MediaDeviceFound { request: string; id: string; kind: string; label: string; chosen: boolean; index: number; count: number; }
  /** MediaDevicesChanged: a built-in event model. A device was plugged in or removed, sent to every service that listed devices (ADR 0129). */
  interface MediaDevicesChanged {}
  /** MediaSpeakerChosen: a built-in event model. `device` is the speaker that `chooseSpeaker` chose (ADR 0129). */
  interface MediaSpeakerChosen { device: string; }
  /** MediaTrackStarted: a built-in event model. A capture call started the track `track` (ADR 0129). */
  interface MediaTrackStarted { track: string; kind: string; device: string; label: string; width: number; height: number; }
  /** MediaTrackEnded: a built-in event model. `reason` is stopped, removed, ended or failed (ADR 0129). */
  interface MediaTrackEnded { track: string; reason: string; }
  /** MediaFailed: a built-in event model. `reason` is one of unsupported, denied, notFound, busy or failed; `message` is a fixed text for the reason (ADR 0129). */
  interface MediaFailed { track: string; call: string; reason: string; message: string; }
  /** MediaFrameKeyReady: a built-in event model. The frame key `keyId` is ready in the frame worker (ADR 0129). */
  interface MediaFrameKeyReady { keyId: number; }
  /** MediaFrameKeyMissing: a built-in event model. A frame of `track` arrived with a key id this page does not have; sent at most every 5 seconds (ADR 0129). */
  interface MediaFrameKeyMissing { track: string; keyId: number; }
  /** MediaFrameRejected: a built-in event model. `count` frames of `track` failed to decrypt; sent at most every 5 seconds (ADR 0129). */
  interface MediaFrameRejected { track: string; count: number; }
  /** MediaCallActive: a built-in event model. `callActive` turned call audio on or off; `background` is true when the phone app keeps call audio running in the background (tac.media.background) (ADR 0129). */
  interface MediaCallActive { on: boolean; background: boolean; }
  /** MediaSending: a built-in event model. `track` is now sent on `connection`; Peers then asks for a new offer (ADR 0129). */
  interface MediaSending { connection: string; track: string; }
  /** MediaTrackArrived: a built-in event model. The other side sent a track; `track` is `<connection>.<mid>`, `kind` is audio or video, and `stream` is the sender's stream id (ADR 0129). */
  interface MediaTrackArrived { connection: string; track: string; kind: string; stream: string; }
  /** MediaTrackMuted: a built-in event model. A remote track stopped or started getting media (ADR 0129). */
  interface MediaTrackMuted { track: string; muted: boolean; }
  /** MediaStats: a built-in event model. One per sent or received track, and one per simulcast layer, named in `layer`; `direction` is send or receive; `bitrate` is in bits per second since the last `stats` call (ADR 0129). */
  interface MediaStats { request: string; connection: string; track: string; layer: string; direction: string; kind: string; bitrate: number; packetsLost: number; lossPercent: number; jitterMs: number; roundTripMs: number; framesPerSecond: number; width: number; height: number; index: number; count: number; }
  /** MediaSpeaking: a built-in event model. A track started or stopped talking (ADR 0129). */
  interface MediaSpeaking { track: string; speaking: boolean; }
  /** MediaLoudest: a built-in event model. The loudest talking track changed (ADR 0129). */
  interface MediaLoudest { track: string; }
  /** MediaAudioBlocked: a built-in event model. The browser blocked remote audio until a click; call `resumeAudio` from one (ADR 0129). */
  interface MediaAudioBlocked {}
  /** RecordingStarted: a built-in event model. `start` began the recording `recording` in `format` (mp4 or webm), saving to `fileName` (ADR NNNN). */
  interface RecordingStarted { recording: string; format: string; fileName: string; }
  /** RecordingPaused: a built-in event model. `pause` paused the recording (ADR NNNN). */
  interface RecordingPaused { recording: string; }
  /** RecordingResumed: a built-in event model. `resume` went on with the recording (ADR NNNN). */
  interface RecordingResumed { recording: string; }
  /** RecordingProgress: a built-in event model, sent every few seconds while recording; `bytes` were saved so far over `seconds` of recording (ADR NNNN). */
  interface RecordingProgress { recording: string; bytes: number; seconds: number; }
  /** RecordingStopped: a built-in event model. `stop` saved the file with `bytes` bytes and `seconds` seconds of recording (ADR NNNN). */
  interface RecordingStopped { recording: string; bytes: number; seconds: number; }
  /** RecordingFailed: a built-in event model. `reason` is one of unsupported, cancelled, denied, full, invalid, unknown or failed; `message` is a fixed text for the reason (ADR NNNN). */
  interface RecordingFailed { recording: string; call: string; reason: string; message: string; }
  /** CodeScanned: a built-in event model. `text` is the text of the one QR code that `CodeScanner.scan` found (ADR 0130). It is untrusted input. */
  interface CodeScanned { text: string; }
  /** ScanFailed: a built-in event model. `reason` is one of cancelled, denied, unsupported or failed (ADR 0130). */
  interface ScanFailed { reason: string; }
  /** CryptoSupport: a built-in event model. Each flag is true when this page can run that algorithm; `keyStore` is "browser", "os" or "none" (ADR 0132). */
  interface CryptoSupport { request: string; x25519: boolean; ed25519: boolean; aesGcm: boolean; hkdf: boolean; pbkdf2: boolean; keyStore: string; }
  /** CryptoKeyMade: a built-in event model. `key` is the key's name; `publicKey` is the raw 32-byte public key of a key pair, or "" for a secret key (ADR 0132). */
  interface CryptoKeyMade { request: string; key: string; publicKey: string; }
  /** CryptoSigned: a built-in event model. `signature` is the 64-byte Ed25519 signature (ADR 0132). */
  interface CryptoSigned { request: string; signature: string; }
  /** CryptoVerified: a built-in event model. `valid` is true when the signature matches (ADR 0132). */
  interface CryptoVerified { request: string; valid: boolean; }
  /** CryptoEncrypted: a built-in event model. `sealed` is version (1 byte), nonce (12), ciphertext and tag (16) (ADR 0132). */
  interface CryptoEncrypted { request: string; sealed: string; }
  /** CryptoDecrypted: a built-in event model. `data` is the opened bytes (ADR 0132). */
  interface CryptoDecrypted { request: string; data: string; }
  /** CryptoDerived: a built-in event model. `bytes` is the HKDF output (ADR 0132). */
  interface CryptoDerived { request: string; bytes: string; }
  /** CryptoHashed: a built-in event model. `digest` is the SHA-256 digest (ADR 0132). */
  interface CryptoHashed { request: string; digest: string; }
  /** CryptoForgotten: a built-in event model. The key, or every key, is gone from this device (ADR 0132). */
  interface CryptoForgotten { request: string; }
  /** CryptoFailed: a built-in event model. `reason` is one of unsupported, invalid, unknown, exists, rejected, locked or failed; `message` is a fixed text for the reason (ADR 0132). */
  interface CryptoFailed { request: string; call: string; reason: string; message: string; }
  /** BlobSaved: a built-in event model. A blob is kept under `key`; `bytes`, `media` and the hex `sha256` describe it (ADR 0134). */
  interface BlobSaved { key: string; bytes: number; media: string; sha256: string; }
  /** BlobFailed: a built-in event model. `reason` is one of quota, size, missing, network, status, unavailable or failed; `message` is a fixed text for the reason (ADR 0134). */
  interface BlobFailed { call: string; key: string; reason: string; message: string; }
  /** BlobChunkRead: a built-in event model with base64 `data` that `Blobs.read` read; `size` is the size of the whole blob (ADR 0134). */
  interface BlobChunkRead { key: string; offset: number; size: number; data: string; }
  /** BlobFound: a built-in event model, one per blob that `Blobs.list` found; `saved` is milliseconds since 1970 (ADR 0134). */
  interface BlobFound { key: string; bytes: number; media: string; sha256: string; saved: number; index: number; count: number; }
  /** BlobsListed: a built-in event model sent after the `BlobFound` events of one `Blobs.list`: how many blobs and bytes the prefix holds, the bytes all blobs use, and the quota (ADR 0134). */
  interface BlobsListed { prefix: string; count: number; bytes: number; usedBytes: number; maxBytes: number; }
  /** BlobRemoved: a built-in event model. `bytes` is the size of the removed blob, or 0 when there was none (ADR 0134). */
  interface BlobRemoved { key: string; bytes: number; }
  /** BlobOpened: a built-in event model with the page URL of a blob, for an img, video or link in a view (ADR 0134). */
  interface BlobOpened { key: string; url: string; }
  /** BlobUploaded: a built-in event model with the answer to `Blobs.upload` (ADR 0134). */
  interface BlobUploaded { upload: string; key: string; status: number; body: string; truncated: boolean; error: string; }
  /** BrowserCallFailed: a built-in event model. A browser API call failed after it started (ADR 0065). */
  interface BrowserCallFailed { api: string; call: string; message: string; }
  /** FilePicked: a built-in event model, one per chosen file, sent to the caller of `Files.pick` (ADR 0116). */
  interface FilePicked { id: string; name: string; size: number; media: string; sha256: string; index: number; count: number; }
  /** FilePickCancelled: a built-in event model. The user closed the file chooser without a file (ADR 0116). */
  interface FilePickCancelled {}
  /** FileDropped: a built-in event model, one per file dropped on a `data-tac-drop-zone` element, sent to every listener (ADR 0116). */
  interface FileDropped { zone: string; id: string; name: string; size: number; media: string; sha256: string; index: number; count: number; }
  /** FileChunkRead: a built-in event model with base64 `data` that `Files.read` read (ADR 0116). */
  interface FileChunkRead { id: string; offset: number; size: number; data: string; }
  /** UploadFinished: a built-in event model with the answer to `Files.upload` (ADR 0116). */
  interface UploadFinished { upload: string; id: string; status: number; body: string; truncated: boolean; error: string; }
  interface TacResourceMap {
    view: HTMLElement;
    lifecycle: AbortSignal;
    resourceLoader: TacResourceLoader;
    taskScheduler: TacTaskScheduler;
    applicationEventPublisher: ApplicationEventPublisher;
    clock: Clock;
    secureRandom: SecureRandom;
    connectivity: Connectivity;
    pageVisibility: PageVisibility;
    preferences: Preferences;
    preferenceStrings: PreferenceStrings;
    documentTitle: DocumentTitle;
    clipboard: TacClipboard;
    share: TacShare;
    files: TacFiles;
    notifications: TacNotifications;
    geolocation: TacGeolocation;
    windowControls: TacWindowControls;
    focus: Focus;
    push: TacPush;
    storageSpace: TacStorageSpace;
    passkeys: TacPasskeys;
    peers: TacPeers;
    media: TacMedia;
    recorder: TacRecorder;
    codeScanner: TacCodeScanner;
    crypto: TacCrypto;
    blobs: TacBlobs;
    locks: TacLocks;
    filePicker: TacFilePicker;
  }
  /** OnEvent: this method listens for one event model, the type of its one parameter (`placed(order: OrderPlaced)`). A payload that does not fit the model is not delivered. When the method's return type is a model, the value it returns is published as that model. Write `@OnEvent`, or `@OnEvent({ condition, id, replay })`. */
  const OnEvent: ApplicationEventListenerAnnotation & ((options?: ApplicationEventListenerOptions) => ApplicationEventListenerAnnotation);
  function Order(value: number): ApplicationEventListenerAnnotation;
  const InBackground: BehaviorBareMarker<ApplicationEventListenerAnnotation>;
  type BehaviorBareMarker<Annotation> = Annotation & (() => Annotation);
  const OnStart: BehaviorBareMarker<ApplicationLifecycleAnnotation>;
  const OnStop: BehaviorBareMarker<ApplicationLifecycleAnnotation>;

  const Setup: BehaviorBareMarker<BehaviorConfigurationAnnotation>;
  interface BehaviorTestOptions {
    partition?: string;
  }
  type BehaviorTestPropertyValue = null | boolean | number | string;
  type BehaviorTestProperties = Record<`tac.${string}` | `yon.${string}`, BehaviorTestPropertyValue>;
  /** Test: this class is a test unit. Pass the Setup class it uses, like `@Test(CatalogTestSetup)`, and optionally `{ partition: "tests" }`. */
  function Test(configuration: BehaviorConstructor, options?: BehaviorTestOptions): BehaviorClassAnnotation;
  /** The members that `ty test` gives every @Test class; `ty types` adds them to each test class it finds. */
  interface BehaviorTestUnit {
    /** The context of the running test case. */
    readonly behaviors: BehaviorContext;
    /** Builds the class and fills its needed fields with the test's @Fake fields, like `this.construct(CatalogService)`. */
    construct<Value extends BehaviorConstructor>(type: Value): InstanceType<Value>;
  }
  const TestSetup: BehaviorBareMarker<BehaviorConfigurationAnnotation>;
  function UseProfiles(...profiles: [string, ...string[]]): BehaviorClassAnnotation;
  function TestSettings(properties: BehaviorTestProperties): BehaviorClassAnnotation;
  const FreshStart: BehaviorBareMarker<BehaviorClassAnnotation>;
  const Fake: BehaviorBareMarker<BehaviorFieldAnnotation>;
  type BehaviorTestInput = null | boolean | number | string | BehaviorTestInput[] | { [key: string]: BehaviorTestInput };
  /** ValueSource: Tachyon runs this test case once for each input, like `@ValueSource([1, 2, 3])`, and passes the input as the one argument. */
  function ValueSource(inputs: [BehaviorTestInput, ...BehaviorTestInput[]]): BehaviorMethodAnnotation;
  /** Assert: checks inside a test case, like JUnit's Assertions. A failed check fails the case with its message. */
  class Assert {
    static equals(expected: unknown, actual: unknown, message?: string): void;
    static isTrue(condition: boolean, message?: string): void;
    static throws(action: () => unknown, message?: string): unknown;
  }
  interface BehaviorParameterAnnotation {
    (target: object, propertyKey: string | symbol | undefined, parameterIndex: number): void;
  }
  type BehaviorPathAnnotation<Annotation> = Annotation & ((path?: string) => Annotation);
  type BehaviorNamedParameterAnnotation = BehaviorParameterAnnotation & ((name?: string) => BehaviorParameterAnnotation);
  interface BehaviorHttpClientOptions {
    path?: string;
    adapter?: string;
    setup?: string;
    /** A name from tac.yon.origins in client/manifest.json: every request, stream and socket of the client goes to that origin. */
    origin?: string;
  }
  /** How the page reconnects a stream or socket. maxTries 0 means no limit. */
  interface BehaviorReconnectPolicy {
    maxTries?: number;
    delayMs?: number;
    maxDelayMs?: number;
    jitterMs?: number;
  }
  interface BehaviorSocketRequestOptions {
    path?: string;
    reconnect?: BehaviorReconnectPolicy;
  }
  interface BehaviorStreamRequestOptions extends BehaviorSocketRequestOptions {
    /** The server-sent event type that carries the messages (the text after `event:`), like "state". Leave it out for messages without a name. */
    event?: string;
    /** The model whose events set the stream's parameters, like "StatsWindow". Each published value fills the {name} parts of the path, sends the other fields after `?`, and opens the stream again; the stream waits for the first value. */
    query?: string;
  }
  type BehaviorStreamPathAnnotation = BehaviorStreamRequestAnnotation & ((options?: string | BehaviorStreamRequestOptions) => BehaviorStreamRequestAnnotation);
  type BehaviorSocketPathAnnotation = BehaviorStreamRequestAnnotation & ((options?: string | BehaviorSocketRequestOptions) => BehaviorStreamRequestAnnotation);
  /** RequestRoute: this class is a controller, and all its routes start with this path, like "/orders". */
  const RequestRoute: BehaviorPathAnnotation<BehaviorClassAnnotation>;
  type BehaviorAccessAnnotation = BehaviorClassAnnotation & BehaviorMethodAnnotation;
  /** Public: anyone may call this route, also a caller who is not signed in. Write it on the controller class or on a route method; the method wins. */
  const Public: BehaviorBareMarker<BehaviorAccessAnnotation>;
  /** SignedIn: any signed-in user may call this route. The @IdentityProvider class says who is signed in. */
  const SignedIn: BehaviorBareMarker<BehaviorAccessAnnotation>;
  /** Allow: only a signed-in user with one of these roles may call this route, like `@Allow(Admin, Editor)`. Each role is a class in server/roles/. */
  function Allow(...roles: [BehaviorConstructor, ...BehaviorConstructor[]]): BehaviorAccessAnnotation;
  /** IdentityProvider: the one class that says who is signed in. Its method `identify(request)` returns `{ user, roles }`, or `null` when nobody is signed in. Put it in server/controllers/<Name>IdentityProvider. */
  const IdentityProvider: BehaviorBareMarker<BehaviorClassAnnotation>;
  /** ErrorHandler: this class handles errors from same-language Yon controllers. Put it in server/controllers/<Name>ErrorHandler. */
  const ErrorHandler: BehaviorBareMarker<BehaviorClassAnnotation>;
  /** HandlesError: handle the native error type declared on the first parameter, with an optional request parameter. This marker takes no arguments. */
  const HandlesError: BehaviorBareMarker<BehaviorErrorMethodAnnotation>;
  /** GetRoute: this method answers GET requests at this path, like "/{id}" (added to the class path). */
  const GetRoute: BehaviorPathAnnotation<BehaviorMethodAnnotation>;
  /** PostRoute: this method answers POST requests at this path (added to the class path). */
  const PostRoute: BehaviorPathAnnotation<BehaviorMethodAnnotation>;
  /** PutRoute: this method answers PUT requests at this path (added to the class path). */
  const PutRoute: BehaviorPathAnnotation<BehaviorMethodAnnotation>;
  /** PatchRoute: this method answers PATCH requests at this path (added to the class path). */
  const PatchRoute: BehaviorPathAnnotation<BehaviorMethodAnnotation>;
  /** DeleteRoute: this method answers DELETE requests at this path (added to the class path). */
  const DeleteRoute: BehaviorPathAnnotation<BehaviorMethodAnnotation>;
  /** StreamRoute: this method answers GET requests at this path with a stream of server-sent events. It yields each message, and its name starts with `stream`, like `async *streamTicks()`. It replaces GetRoute with Stream. */
  const StreamRoute: BehaviorPathAnnotation<BehaviorStreamRouteAnnotation>;
  /** SocketRoute: this class is a controller that keeps a WebSocket open at this path, like "/chat". Tachyon makes one object for each connection, as Jakarta's @ServerEndpoint does. Messages are JSON text, at most 64 KiB, from pages on the same origin. */
  const SocketRoute: BehaviorPathAnnotation<BehaviorClassAnnotation>;
  /** OnOpen: runs this method when a browser opens the socket, like `onOpen(session: SocketSession)`. */
  const OnOpen: BehaviorBareMarker<BehaviorSocketSessionAnnotation>;
  /** OnMessage: runs this method for each message from the browser. The message is checked against the model type of the second parameter first, like `onMessage(session: SocketSession, message: ChatMessage)`. */
  const OnMessage: BehaviorBareMarker<BehaviorSocketMessageAnnotation>;
  /** OnClose: runs this method when the socket closes, always last, like `onClose(session: SocketSession)`. */
  const OnClose: BehaviorBareMarker<BehaviorSocketSessionAnnotation>;
  /** OnError: runs this method when OnOpen or OnMessage fails, like `onError(session: SocketSession, error: unknown)`. The socket then closes with code 1011. */
  const OnError: BehaviorBareMarker<BehaviorSocketErrorAnnotation>;
  /** ResponseStatus: use 200..299 on a route, or 400..599 on HandlesError (which defaults to 500). */
  function ResponseStatus(status: number): BehaviorMethodAnnotation;
  /** FromPath: this argument is a value from the path, like {id}. */
  const FromPath: BehaviorNamedParameterAnnotation;
  /** FromQuery: this argument is a value from the query string (after `?`). */
  const FromQuery: BehaviorNamedParameterAnnotation;
  /** FromBody: this argument is the request body, read as JSON. */
  const FromBody: BehaviorParameterAnnotation & (() => BehaviorParameterAnnotation);
  /** FromHeader: this argument is the value of a request header. */
  const FromHeader: BehaviorNamedParameterAnnotation;
  /** FromCookie: this argument is the value of a cookie. */
  const FromCookie: BehaviorNamedParameterAnnotation;
  /** FromIdentity: this argument is the identity of the signed-in caller, as the identity provider returned it. */
  const FromIdentity: BehaviorParameterAnnotation & (() => BehaviorParameterAnnotation);
  /** HTTPClient: this class sends HTTP requests, and their paths start with this path, like "/api/orders". */
  const HTTPClient: BehaviorClassAnnotation & ((options?: string | BehaviorHttpClientOptions) => BehaviorClassAnnotation);
  /** GetRequest: calling this method sends a GET request to this path (added to the class path). */
  const GetRequest: BehaviorPathAnnotation<BehaviorRequestMethodAnnotation>;
  /** PostRequest: calling this method sends a POST request to this path (added to the class path). */
  const PostRequest: BehaviorPathAnnotation<BehaviorRequestMethodAnnotation>;
  /** PutRequest: calling this method sends a PUT request to this path (added to the class path). */
  const PutRequest: BehaviorPathAnnotation<BehaviorRequestMethodAnnotation>;
  /** PatchRequest: calling this method sends a PATCH request to this path (added to the class path). */
  const PatchRequest: BehaviorPathAnnotation<BehaviorRequestMethodAnnotation>;
  /** DeleteRequest: calling this method sends a DELETE request to this path (added to the class path). */
  const DeleteRequest: BehaviorPathAnnotation<BehaviorRequestMethodAnnotation>;
  /** StreamRequest: Tachyon opens a stream of server-sent events at this path (added to the class path) when the client is first used, and closes it with the component or service that uses it. Each message is checked against the model type of the method's one parameter, passed to the method, and then published as that model's event for OnEvent listeners, like `streamTicks(tick: Tick) {}`. With `{"event": "state"}` it reads only messages of that server-sent event type. */
  const StreamRequest: BehaviorStreamPathAnnotation;
  /** SocketRequest: Tachyon opens a WebSocket at this path (added to the class path) when the client is first used, and closes it with the component or service that uses it. Each message is checked against the model type of the method's one parameter, passed to the method, and published as that model's event for OnEvent listeners, like `receive(message: ChatMessage) {}`. The client also gets `send(message)`: declare it with `declare send: SocketSend<ChatMessage>`. */
  const SocketRequest: BehaviorSocketPathAnnotation;
  /** PathVariable: this argument fills a part of the request path, like {id}. */
  const PathVariable: BehaviorNamedParameterAnnotation;
  /** RequestParam: this argument is sent as a value in the query string (after `?`). */
  const RequestParam: BehaviorNamedParameterAnnotation;
  /** RequestBody: this argument is sent as the request body, as JSON. */
  const RequestBody: BehaviorParameterAnnotation & (() => BehaviorParameterAnnotation);
  /** RequestHeader: this argument is sent as the value of a request header. */
  const RequestHeader: BehaviorNamedParameterAnnotation;
  const Service: BehaviorBareMarker<BehaviorClassAnnotation>;
  /** Delegate: marks a class that services use for part of their work. Tachyon creates it and gives it to the classes that ask for it with Needs. */
  const Delegate: BehaviorBareMarker<BehaviorClassAnnotation>;
  interface BehaviorScopeOptions { value: 'singleton' | 'prototype'; }
  function Lifetime(options: BehaviorScopeOptions): BehaviorClassAnnotation;
  function Lifetime(lifetime: 'singleton' | 'request' | 'transient'): BehaviorClassAnnotation;
  /** NeedsAll: build this class and fill every declared field from the properties or providers with the same names. It takes no field list, and the class declares no constructor. */
  const NeedsAll: BehaviorBareMarker<BehaviorClassAnnotation>;
  interface BehaviorScheduledOptions { fixedDelaySeconds: number; initialDelaySeconds?: number; }
  function Schedule(options: BehaviorScheduledOptions): BehaviorClassAnnotation;
  const Id: BehaviorBareMarker<BehaviorFieldAnnotation>;
  const Needs: BehaviorBareMarker<BehaviorFieldAnnotation> & ((...providers: [BehaviorConstructor, ...BehaviorConstructor[]]) => BehaviorClassAnnotation);
  function Named(provider: string): BehaviorFieldAnnotation;
  /** LocalState: keep this Tac service field in the browser's localStorage. The value comes back after a reload and in later visits on this device. Values are JSON, at most 64 KiB. Never keep a secret here. */
  const LocalState: BehaviorBareMarker<BehaviorFieldAnnotation>;
  /** SessionState: keep this Tac service field in the browser's sessionStorage. The value comes back after a reload in the same tab only. Values are JSON, at most 64 KiB. Never keep a secret here. */
  const SessionState: BehaviorBareMarker<BehaviorFieldAnnotation>;
  /** CacheSettings: names the cache that this class's Cached methods use, and sets its limits. In Tac, a cache that the Setup does not configure is kept in the browser Cache API (in memory only where that API is missing). */
  function CacheSettings(options: BehaviorCacheConfigOptions): BehaviorClassAnnotation;
  /** Cached: keep this method's answer in the class cache, on a service or an HTTPClient method (ADR 0087). The cache key is the parameters marked @CacheKey, or every parameter when none is marked. */
  const Cached: BehaviorBareMarker<BehaviorCacheMethodAnnotation>;
  /** CacheKey: this parameter is part of the cache key of its @Cached method. */
  const CacheKey: BehaviorParameterAnnotation & (() => BehaviorParameterAnnotation);
  /** ClearCache: after this method runs, remove the cached answer of `method`. Parameters with the same names as that method's key parameters choose the entry. */
  function ClearCache(options: BehaviorCacheMutationOptions): BehaviorCacheMethodAnnotation;
  /** UpdateCache: after this method runs, store its answer as the cached answer of `method`. Parameters are matched by name. */
  function UpdateCache(options: BehaviorCacheMutationOptions): BehaviorCacheMethodAnnotation;
  /** PageDefaults: this parameter is a page request. With sizes, it fills in missing page values; without sizes, it marks the page parameter of a Store query. */
  const PageDefaults: BehaviorParameterAnnotation & ((options?: BehaviorPageableDefaultOptions) => BehaviorParameterAnnotation);
  /** Entity: this class is stored by the named entity adapter. Mark its identifier field with @Id. */
  function Entity(options: BehaviorEntityOptions): BehaviorClassAnnotation;
  function Table(name: string): BehaviorClassAnnotation;
  /** Gateway: Tachyon writes this method: it calls the named class or command. Leave its body empty and declare the answer as `Promise<Report | void>`. */
  function Gateway(options: BehaviorGatewayOptions): BehaviorRequestMethodAnnotation;
  function Description(text: string): BehaviorClassAnnotation;
  function Retry(options: BehaviorRetryableOptions): BehaviorAsyncMethodAnnotation;
  function Every(interval: string): BehaviorMethodAnnotation;
  function MaxAtOnce(options: BehaviorConcurrencyLimitOptions): BehaviorAsyncMethodAnnotation;
  function AllOrNothing(options: BehaviorTransactionalOptions): BehaviorAsyncMethodAnnotation;
  const Converter: BehaviorBareMarker<BehaviorClassAnnotation>;
  /** Convert: the compiler writes this method. It reads its one parameter and builds the result from `fields`. */
  function Convert(options: BehaviorMappingOptions): BehaviorPromiseMethodAnnotation;
  /** Store: a contract with no implementation, like a Spring Data repository interface. It names the Entity class it keeps, like `@Store(Product, { fields: ["id"], defaultSize: 20, maxSize: 100 })`, and Tachyon writes each query. `setup` names the Setup that builds its behavior context. */
  function Store<Entity extends BehaviorConstructor>(entity: Entity, options: BehaviorRepositoryOptions<InstanceType<Entity>>): BehaviorClassAnnotation;
  /** Repository: the base of a Store, like Spring Data's CrudRepository. A Store that extends `Repository<Entity, Id>` gets findById, findAll, save and deleteById without declaring them, and Tachyon writes each one. */
  abstract class Repository<Entity extends object, Id extends string | number> {
    /** findById: the entity with this id, or null. */
    findById(id: Id): Promise<Entity | null>;
    /** findAll: one page of entities, ordered by id. Pass `{}` for the first page of the default size. */
    findAll(page: BehaviorPageInput): Promise<Entity[]>;
    /** save: insert or replace the entity, and answer the saved entity. */
    save(entity: Entity): Promise<Entity>;
    /** deleteById: delete the entity with this id, and answer how many entities were deleted. */
    deleteById(id: Id): Promise<number>;
  }
  /** Query: the compiler writes this Store method from the query plan. Mark its page parameter with @PageDefaults. */
  function Query(options: BehaviorQueryOptions): BehaviorPromiseMethodAnnotation;
  /** Settings: fill this class's fields from environment variables that start with `prefix`. Field types and defaults come from the field declarations; put @Min and @Max on number fields. */
  function Settings(options: BehaviorConfigurationPropertiesOptions): BehaviorClassAnnotation;
  function WhenProfile(...profiles: [string, ...string[]]): BehaviorConfigurationAnnotation;
  function WhenSetting(options: BehaviorConditionalOptions): BehaviorConfigurationAnnotation;
  function Setting(options: string | BehaviorValueOptions): BehaviorFieldAnnotation;
  const Checked: BehaviorBareMarker<BehaviorClassAnnotation>;
  /** Check: check this parameter against the fields of its declared type, which is a @Checked class. */
  const Check: BehaviorParameterAnnotation & (() => BehaviorParameterAnnotation);
  const Required: BehaviorBareMarker<BehaviorFieldAnnotation>;
  const NotEmpty: BehaviorBareMarker<BehaviorFieldAnnotation>;
  function Length(options: BehaviorSizeOptions): BehaviorFieldAnnotation;
  function Min(value: number): BehaviorFieldAnnotation;
  function Max(value: number): BehaviorFieldAnnotation;
}
