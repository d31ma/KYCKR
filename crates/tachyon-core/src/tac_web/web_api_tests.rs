#![allow(clippy::expect_used)]

use super::WebLanguage;
use std::path::Path;
use std::process::Command;
use yckr_core::node_driver::NodeDriver;

struct WebApis;

impl WebApis {
    const RUNTIME: &str = include_str!("../template/tac-web.js");
    const MOST_RUNTIME_BYTES: usize = 18_700;
    const DRIVER_DEADLINE: std::time::Duration = std::time::Duration::from_mins(2);

    const RUNTIME_DRIVER: &str = ";(0, eval)(await readFile('./tac-web.js', 'utf8'))\n\
         const web = globalThis[Symbol.for('tachyon.tac.web')]\n\
         const ask = (api, call, args) => JSON.parse(web.host(JSON.stringify({ api, call, args })))\n\
         const report = {\n\
         \x20 before: Date.now(),\n\
         \x20 now: ask('clock', 'now').value,\n\
         \x20 monotonic: ask('clock', 'monotonic').value,\n\
         \x20 zone: ask('clock', 'timeZone').value,\n\
         \x20 bytes: ask('secureRandom', 'bytes', [16]).value,\n\
         \x20 uuid: ask('secureRandom', 'uuid').value,\n\
         \x20 tooMany: ask('secureRandom', 'bytes', [65537]).error,\n\
         \x20 unknown: ask('clipboard', 'constructor').error,\n\
         \x20 inherited: ask('clock', 'toString').error,\n\
         \x20 broken: JSON.parse(web.host('{')).error,\n\
         \x20 resources: [typeof web.clock.now, typeof web.secureRandom.uuid],\n\
         }\n\
         report.after = Date.now()\n\
         console.log(JSON.stringify(report))\n";

    const RUST_SERVICE: &str = "#[Service]\n#[derive(Default)]\nstruct StampService {\n    \
         clock: Clock,\n    secure_random: SecureRandom,\n}\n\n\
         impl StampService {\n    \
         pub fn now(&self) -> f64 {\n        self.clock.now_ms()\n    }\n\n    \
         pub fn zone(&self) -> String {\n        self.clock.time_zone().unwrap_or_default()\n    }\n\n    \
         pub fn token(&self) -> String {\n        self.secure_random.uuid().unwrap_or_default()\n    }\n\n    \
         pub fn count(&self) -> i64 {\n        self.secure_random.bytes(16).map_or(-1, |bytes| bytes.len() as i64)\n    }\n\n    \
         pub fn refused(&self) -> String {\n        self.secure_random.bytes(65537).err().unwrap_or_default()\n    }\n}\n";

    const GO_SERVICE: &str = "// @Service\ntype StampService struct {\n\t// @Needs\n\tclock Clock\n\t// @Needs\n\tsecureRandom SecureRandom\n}\n\n\
         func (stamp *StampService) Now() float64 {\n\tvalue, _ := stamp.clock.NowMs()\n\treturn value\n}\n\n\
         func (stamp *StampService) Zone() string {\n\tvalue, _ := stamp.clock.TimeZone()\n\treturn value\n}\n\n\
         func (stamp *StampService) Token() string {\n\tvalue, _ := stamp.secureRandom.UUID()\n\treturn value\n}\n\n\
         func (stamp *StampService) Count() int {\n\tbytes, _ := stamp.secureRandom.Bytes(16)\n\treturn len(bytes)\n}\n\n\
         func (stamp *StampService) Refused() string {\n\t_, err := stamp.secureRandom.Bytes(65537)\n\treturn err.Error()\n}\n";

    const CPP_SERVICE: &str = "#pragma once\n#include <stdexcept>\n#include <string>\n\nclass [[Service]] StampService {\npublic:\n    [[Needs]] Clock& clock;\n    [[Needs]] SecureRandom& secureRandom;\n\n    \
         double now() { return clock.nowMs(); }\n\n    \
         std::string zone() { return clock.timeZone(); }\n\n    \
         std::string token() { return secureRandom.uuid(); }\n\n    \
         int count() { return static_cast<int>(secureRandom.bytes(16).size()); }\n\n    \
         std::string refused() {\n        try {\n            secureRandom.bytes(65537);\n            return \"\";\n        } catch (const std::runtime_error& problem) {\n            return problem.what();\n        }\n    }\n};\n";

    const CPP_STANDARD: &str = "#pragma once\n#include <chrono>\n#include <random>\n\nclass [[Service]] StampService {\npublic:\n    \
         bool seeded() {\n        std::random_device device;\n        return device() != device() || device() != device();\n    }\n\n    \
         bool ticking() {\n        auto now = std::chrono::system_clock::now().time_since_epoch();\n        auto steady = std::chrono::steady_clock::now().time_since_epoch();\n        return std::chrono::duration_cast<std::chrono::seconds>(now).count() > 1700000000 && steady.count() > 0;\n    }\n};\n";

    const STANDARD_DRIVER: &str = ";(0, eval)(await readFile('./tac-web.js', 'utf8'))\n\
         const { default: StampService } = await import('./StampService.js')\n\
         const stamp = new StampService({})\n\
         console.log(JSON.stringify({ seeded: stamp.seeded(), ticking: stamp.ticking() }))\n\
         process.exit(0)\n";

    const SWIFT_SERVICE: &str = "@Service\nfinal class StampService {\n    private let clock = Clock()\n    private let secureRandom = SecureRandom()\n\n    \
         func now() -> Double {\n        clock.nowMs()\n    }\n\n    \
         func zone() throws -> String {\n        try clock.timeZone()\n    }\n\n    \
         func token() throws -> String {\n        try secureRandom.uuid()\n    }\n\n    \
         func count() -> Int {\n        (try? secureRandom.bytes(16).count) ?? -1\n    }\n\n    \
         func refused() -> String {\n        do {\n            _ = try secureRandom.bytes(65537)\n            return \"\"\n        } catch {\n            return String(describing: error)\n        }\n    }\n}\n";

    const CSHARP_SERVICE: &str = "[Service]\npublic class StampService\n{\n    \
         private readonly Clock clock = new();\n    private readonly SecureRandom secureRandom = new();\n\n    \
         public double Now() => clock.NowMs();\n\n    \
         public string Zone() => clock.TimeZone();\n\n    \
         public string Token() => secureRandom.Uuid();\n\n    \
         public int Count() => secureRandom.Bytes(16).Length;\n\n    \
         public string Refused()\n    {\n        try\n        {\n            secureRandom.Bytes(65537);\n            return \"\";\n        }\n        \
         catch (System.InvalidOperationException error)\n        {\n            return error.Message;\n        }\n    }\n}\n";

    const DART_SERVICE: &str = "@Service()\nclass StampService {\n  @Needs()\n  final Clock clock;\n  @Needs()\n  final SecureRandom secureRandom;\n\n  \
         double now() => clock.nowMs();\n\n  \
         String zone() => clock.timeZone();\n\n  \
         String token() => secureRandom.uuid();\n\n  \
         int count() => secureRandom.bytes(16).length;\n\n  \
         String refused() {\n    try {\n      secureRandom.bytes(65537);\n      return '';\n    } on StateError catch (error) {\n      return error.message;\n    }\n  }\n}\n";

    const RUBY_SERVICE: &str = "#[Service]\nclass StampService\n  \
         def now\n    Clock.new.now_ms\n  end\n\n  \
         def zone\n    Clock.new.time_zone\n  end\n\n  \
         def token\n    SecureRandom.new.uuid\n  end\n\n  \
         def count\n    SecureRandom.new.bytes(16).length\n  end\n\n  \
         def refused\n    SecureRandom.new.bytes(65537)\n    \"\"\n  rescue RuntimeError => error\n    error.message\n  end\nend\n";

    const RUST_LISTENER: &str = r"#[Service]
#[derive(Default)]
struct StampService {
    connectivity: Connectivity,
    page_visibility: PageVisibility,
    preferences: Preferences,
    online: bool,
    visible: bool,
    scheme: String,
    language: String,
}

impl StampService {
    pub fn reachable(&self) -> bool {
        self.connectivity.online().unwrap_or(true)
    }

    pub fn shown(&self) -> bool {
        self.page_visibility.visible().unwrap_or(true)
    }

    pub fn theme(&self) -> String {
        self.preferences.scheme().unwrap_or_default()
    }

    pub fn motion(&self) -> String {
        self.preferences.motion().unwrap_or_default()
    }

    pub fn locale(&self) -> String {
        self.preferences.language().unwrap_or_default()
    }

    #[OnEvent]
    pub fn connectivity_changed(&mut self, changed: ConnectivityChanged) {
        self.online = changed.online;
    }

    #[OnEvent]
    pub fn visibility_changed(&mut self, changed: VisibilityChanged) {
        self.visible = changed.visible;
    }

    #[OnEvent]
    pub fn preferences_changed(&mut self, changed: PreferencesChanged) {
        self.scheme = changed.scheme;
        self.language = changed.language;
    }
}
";

    const SWIFT_LISTENER: &str = r#"@Service
final class StampService {
    private let connectivity = Connectivity()
    private let pageVisibility = PageVisibility()
    private let preferences = Preferences()
    var online: Bool = false
    var visible: Bool = false
    var scheme: String = ""
    var language: String = ""

    func reachable() throws -> Bool {
        try connectivity.online()
    }

    func shown() throws -> Bool {
        try pageVisibility.visible()
    }

    func theme() throws -> String {
        try preferences.scheme()
    }

    func motion() throws -> String {
        try preferences.motion()
    }

    func locale() throws -> String {
        try preferences.language()
    }

    @OnEvent
    func connectivityChanged(_ changed: ConnectivityChanged) {
        online = changed.online
    }

    @OnEvent
    func visibilityChanged(_ changed: VisibilityChanged) {
        visible = changed.visible
    }

    @OnEvent
    func preferencesChanged(_ changed: PreferencesChanged) {
        scheme = changed.scheme
        language = changed.language
    }
}
"#;

    const GO_LISTENER: &str = "// @Service
type StampService struct {
	// @Needs
	connectivity Connectivity
	// @Needs
	pageVisibility PageVisibility
	// @Needs
	preferences Preferences
	Online   bool
	Visible  bool
	Scheme   string
	Language string
}

func (stamp *StampService) Reachable() bool {
	value, _ := stamp.connectivity.Online()
	return value
}

func (stamp *StampService) Shown() bool {
	value, _ := stamp.pageVisibility.Visible()
	return value
}

func (stamp *StampService) Theme() string {
	value, _ := stamp.preferences.Scheme()
	return value
}

func (stamp *StampService) Motion() string {
	value, _ := stamp.preferences.Motion()
	return value
}

func (stamp *StampService) Locale() string {
	value, _ := stamp.preferences.Language()
	return value
}

// @OnEvent
func (stamp *StampService) HearConnectivity(changed ConnectivityChanged) {
	stamp.Online = changed.Online
}

// @OnEvent
func (stamp *StampService) HearVisibility(changed VisibilityChanged) {
	stamp.Visible = changed.Visible
}

// @OnEvent
func (stamp *StampService) HearPreferences(changed PreferencesChanged) {
	stamp.Scheme = changed.Scheme
	stamp.Language = changed.Language
}
";

    const CPP_LISTENER: &str = r"#pragma once
#include <string>

class [[Service]] StampService {
public:
    [[Needs]] Connectivity& connectivity;
    [[Needs]] PageVisibility& pageVisibility;
    [[Needs]] Preferences& preferences;
    bool online = false;
    bool visible = false;
    std::string scheme;
    std::string language;

    bool reachable() { return connectivity.online(); }

    bool shown() { return pageVisibility.visible(); }

    std::string theme() { return preferences.scheme(); }

    std::string motion() { return preferences.motion(); }

    std::string locale() { return preferences.language(); }

    [[OnEvent]] void hearConnectivity(const ConnectivityChanged& changed) { online = changed.online; }

    [[OnEvent]] void hearVisibility(const VisibilityChanged& changed) { visible = changed.visible; }

    [[OnEvent]] void hearPreferences(const PreferencesChanged& changed) {
        scheme = changed.scheme;
        language = changed.language;
    }
};
";

    const CSHARP_LISTENER: &str = r#"[Service]
public class StampService
{
    private readonly Connectivity connectivity = new();
    private readonly PageVisibility pageVisibility = new();
    private readonly Preferences preferences = new();
    public bool Online = false;
    public bool Visible = false;
    public string Scheme = "";
    public string Language = "";

    public bool Reachable() => connectivity.Online();

    public bool Shown() => pageVisibility.Visible();

    public string Theme() => preferences.Scheme();

    public string Motion() => preferences.Motion();

    public string Locale() => preferences.Language();

    [OnEvent]
    public void HearConnectivity(ConnectivityChanged changed)
    {
        Online = changed.Online;
    }

    [OnEvent]
    public void HearVisibility(VisibilityChanged changed)
    {
        Visible = changed.Visible;
    }

    [OnEvent]
    public void HearPreferences(PreferencesChanged changed)
    {
        Scheme = changed.Scheme;
        Language = changed.Language;
    }
}
"#;

    const DART_LISTENER: &str = r"@Service()
class StampService {
  @Needs()
  final Connectivity connectivity;
  @Needs()
  final PageVisibility pageVisibility;
  @Needs()
  final Preferences preferences;
  bool online = false;
  bool visible = false;
  String scheme = '';
  String language = '';

  bool reachable() => connectivity.online();

  bool shown() => pageVisibility.visible();

  String theme() => preferences.scheme();

  String motion() => preferences.motion();

  String locale() => preferences.language();

  @OnEvent
  void connectivityChanged(ConnectivityChanged changed) {
    online = changed.online;
  }

  @OnEvent
  void visibilityChanged(VisibilityChanged changed) {
    visible = changed.visible;
  }

  @OnEvent
  void preferencesChanged(PreferencesChanged changed) {
    scheme = changed.scheme;
    language = changed.language;
  }
}
";

    const RUBY_LISTENER: &str = r#"#[Service]
class StampService
  attr_accessor :online, :visible, :scheme, :language

  def initialize
    @online = false
    @visible = false
    @scheme = ""
    @language = ""
  end

  def reachable
    Connectivity.new.online
  end

  def shown
    PageVisibility.new.visible
  end

  def theme
    Preferences.new.scheme
  end

  def motion
    Preferences.new.motion
  end

  def locale
    Preferences.new.language
  end

  # @param changed [ConnectivityChanged]
  #[OnEvent]
  def connectivity_changed(changed)
    @online = changed.online
  end

  # @param changed [VisibilityChanged]
  #[OnEvent]
  def visibility_changed(changed)
    @visible = changed.visible
  end

  # @param changed [PreferencesChanged]
  #[OnEvent]
  def preferences_changed(changed)
    @scheme = changed.scheme
    @language = changed.language
  end
end
"#;

    const LUA_SERVICE: &str = "-- @Service\n---@class StampService\nStampService = {}\n\n---@return number\nfunction StampService:now()\n  return Clock:now_ms()\nend\n\n---@return string\nfunction StampService:zone()\n  return Clock:time_zone()\nend\n\n---@return string\nfunction StampService:token()\n  return SecureRandom:uuid()\nend\n\n---@return integer\nfunction StampService:count()\n  return #SecureRandom:bytes(16)\nend\n\n---@return string\nfunction StampService:refused()\n  local ok, failure = pcall(SecureRandom.bytes, SecureRandom, 65537)\n  return ok and \"\" or failure\nend\n";

    const LUA_LISTENER: &str = "-- @Service\n---@class StampService\nStampService = {\n  ---@type boolean\n  online = false,\n  ---@type boolean\n  visible = false,\n  ---@type string\n  scheme = \"\",\n  ---@type string\n  language = \"\",\n}\n\n---@return boolean\nfunction StampService:reachable()\n  return Connectivity:online()\nend\n\n---@return boolean\nfunction StampService:shown()\n  return PageVisibility:visible()\nend\n\n---@return string\nfunction StampService:theme()\n  return Preferences:scheme()\nend\n\n---@return string\nfunction StampService:motion()\n  return Preferences:motion()\nend\n\n---@return string\nfunction StampService:locale()\n  return Preferences:language()\nend\n\n---@param changed ConnectivityChanged\n---@return nil\n-- @OnEvent\nfunction StampService:connectivity_changed(changed)\n  self.online = changed.online\nend\n\n---@param changed VisibilityChanged\n---@return nil\n-- @OnEvent\nfunction StampService:visibility_changed(changed)\n  self.visible = changed.visible\nend\n\n---@param changed PreferencesChanged\n---@return nil\n-- @OnEvent\nfunction StampService:preferences_changed(changed)\n  self.scheme = changed.scheme\n  self.language = changed.language\nend\n";

    const LUA_PROMPTS: &str = "-- @Service\n---@class StampService\nStampService = {\n  ---@type string\n  pasted = \"\",\n  ---@type boolean\n  shared = false,\n  ---@type string\n  permission = \"\",\n  ---@type number\n  latitude = 0.0,\n  ---@type string\n  failure = \"\",\n}\n\n---@param text string\n---@return nil\nfunction StampService:copy(text)\n  Clipboard:write_text(text)\nend\n\n---@return nil\nfunction StampService:paste()\n  Clipboard:read_text()\nend\n\n---@return nil\nfunction StampService:tell()\n  Share:open(\"Title\", \"Text\", \"https://example.com/\")\nend\n\n---@return nil\nfunction StampService:ask()\n  Notifications:request_permission()\nend\n\n---@return nil\nfunction StampService:notify()\n  Notifications:show(\"Hello\", \"Body\")\nend\n\n---@return nil\nfunction StampService:locate()\n  Geolocation:current_position()\nend\n\n---@return string\nfunction StampService:denied()\n  local ok, failure = pcall(Notifications.show, Notifications, \"Hello\", \"Body\")\n  return ok and \"\" or failure\nend\n\n---@param read ClipboardTextRead\n---@return nil\n-- @OnEvent\nfunction StampService:hear_clipboard(read)\n  self.pasted = read.text\nend\n\n---@param finished ShareFinished\n---@return nil\n-- @OnEvent\nfunction StampService:hear_share(finished)\n  self.shared = finished ~= nil\nend\n\n---@param changed NotificationPermissionChanged\n---@return nil\n-- @OnEvent\nfunction StampService:hear_permission(changed)\n  self.permission = changed.permission\nend\n\n---@param found PositionFound\n---@return nil\n-- @OnEvent\nfunction StampService:hear_position(found)\n  self.latitude = found.latitude\nend\n\n---@param failed BrowserCallFailed\n---@return nil\n-- @OnEvent\nfunction StampService:hear_failure(failed)\n  self.failure = failed.api .. \".\" .. failed.call .. \": \" .. failed.message\nend\n";

    const BROWSER_STUBS: &str = "Object.defineProperty(globalThis, 'navigator', { configurable: true, value: { onLine: false, language: 'fr' } })
globalThis.document = { visibilityState: 'hidden', addEventListener: (type, listener) => { watched[`document:${type}`] = listener } }
globalThis.addEventListener = (type, listener) => { watched[`window:${type}`] = listener }
const media = { '(prefers-color-scheme: dark)': { matches: true }, '(prefers-reduced-motion: reduce)': { matches: false } }
for (const [query, list] of Object.entries(media)) list.addEventListener = (type, listener) => { watched[`${query}:${type}`] = listener }
globalThis.matchMedia = (query) => media[query]
";

    const WATCH_DRIVER: &str = "const watched = {}
__BROWSER_STUBS__
;(0, eval)(`${await readFile('./tac-web.js', 'utf8')}\nglobalThis.TacWebApis = TacWebApis`)
const web = globalThis[Symbol.for('tachyon.tac.web')]
const ask = (api, call) => JSON.parse(web.host(JSON.stringify({ api, call, args: [] }))).value
const values = { online: ask('connectivity', 'online'), visible: ask('pageVisibility', 'visible'), scheme: ask('preferences', 'scheme'), motion: ask('preferences', 'motion'), language: ask('preferences', 'language') }
const published = []
TacWebApis.watch({ publish: (name, value) => published.push([name, value]), send: () => {} })
navigator.onLine = true
watched['window:online']()
document.visibilityState = 'visible'
watched['document:visibilitychange']()
media['(prefers-color-scheme: dark)'].matches = false
watched['(prefers-color-scheme: dark):change']()
console.log(JSON.stringify({ values, published, watched: Object.keys(watched).sort() }))
";

    const GRANT_STUBS: &str = r#"const effects = { written: [], shown: [], sent: [] }
const grants = { content: 'clipboard share notifications geolocation' }
globalThis.document = { visibilityState: 'visible', addEventListener: () => {}, querySelector: (selector) => selector === 'meta[name="tachyon-browser-apis"]' ? grants : null }
const activation = { isActive: true }
Object.defineProperty(globalThis, 'navigator', { configurable: true, value: {
  onLine: true, language: 'en', userActivation: activation,
  clipboard: { writeText: async (text) => { if (text === 'refused') throw new Error('Write denied'); effects.written.push(text) }, readText: async () => 'from the clipboard' },
  share: async (data) => { effects.shared = data },
  geolocation: { getCurrentPosition: (found, failed, options) => { effects.timeout = options.timeout; found({ coords: { latitude: 48.85, longitude: 2.35, accuracy: 12 }, timestamp: 1700000000000 }) } },
} })
globalThis.Notification = class { static permission = 'default'; static requestPermission = async () => 'granted'; constructor(title, options) { effects.shown.push([title, options.body]) } }
"#;

    const GRANTS_DRIVER: &str = r"__GRANT_STUBS__
;(0, eval)(`${await readFile('./tac-web.js', 'utf8')}\nglobalThis.TacWebApis = TacWebApis`)
const web = globalThis[Symbol.for('tachyon.tac.web')]
TacWebApis.events = { publish: (name, value) => effects.sent.push(['everyone', name, value]), send: (owner, name, value) => effects.sent.push([owner?.name ?? 'everyone', name, value]) }
const ask = (api, call, args = []) => JSON.parse(web.host(JSON.stringify({ api, call, args })))
const owner = { name: 'caller' }
const asOwner = (api, call, args) => web.calling(owner, () => ask(api, call, args))
const answers = {}
answers.write = asOwner('clipboard', 'writeText', ['copied'])
answers.refusedWrite = asOwner('clipboard', 'writeText', ['refused'])
answers.read = asOwner('clipboard', 'readText')
answers.share = asOwner('share', 'open', ['Title', 'Text', 'https://example.com/'])
answers.permission = ask('notifications', 'permission')
answers.early = ask('notifications', 'show', ['Hello', 'Body'])
answers.request = asOwner('notifications', 'requestPermission')
answers.position = ask('geolocation', 'currentPosition')
Notification.permission = 'granted'
answers.show = ask('notifications', 'show', ['Hello', 'Body'])
activation.isActive = false
answers.noGesture = asOwner('clipboard', 'readText')
answers.locateWithoutGesture = ask('geolocation', 'currentPosition')
grants.content = 'share'
answers.notGranted = asOwner('clipboard', 'readText')
answers.permissionNotGranted = ask('notifications', 'permission')
await new Promise((resolve) => setTimeout(resolve, 0))
console.log(JSON.stringify({ answers, effects }))
";

    const BRIDGE_DRIVER: &str = r"__GRANT_STUBS__
const calls = []
const host = {
  'browserApi.clipboard.writeText': ({ text }) => text === 'refused' ? JSON.stringify({ error: 'Host denied' }) : JSON.stringify({ value: null }),
  'browserApi.clipboard.readText': () => ({ value: 'from the host' }),
  'browserApi.notifications.requestPermission': () => JSON.stringify({ value: 'granted' }),
  'browserApi.notifications.show': () => '{}',
  'browserApi.geolocation.currentPosition': () => JSON.stringify({ value: { coords: { latitude: 1, longitude: 2, accuracy: 3 }, timestamp: 4 } }),
}
globalThis.__tachyonNativeHostCall = async (capability, payload) => { calls.push([capability, JSON.parse(payload)]); return host[capability](JSON.parse(payload)) }
globalThis.__tachyonBrowserApiBridge = Object.freeze(['clipboard', 'notifications', 'geolocation'])
globalThis.__tachyonNotificationPermission = 'denied'
;(0, eval)(`${await readFile('./tac-web.js', 'utf8')}\nglobalThis.TacWebApis = TacWebApis`)
const web = globalThis[Symbol.for('tachyon.tac.web')]
TacWebApis.events = { publish: () => {}, send: (owner, name, value) => effects.sent.push([owner?.name ?? 'everyone', name, value]) }
const ask = (api, call, args = []) => JSON.parse(web.host(JSON.stringify({ api, call, args })))
const owner = { name: 'caller' }
const asOwner = (api, call, args) => web.calling(owner, () => ask(api, call, args))
const tick = () => new Promise((resolve) => setTimeout(resolve, 0))
const answers = { permissionBefore: ask('notifications', 'permission'), early: ask('notifications', 'show', ['Hi', 'There']) }
answers.write = asOwner('clipboard', 'writeText', ['copied'])
answers.refused = asOwner('clipboard', 'writeText', ['refused'])
answers.read = asOwner('clipboard', 'readText')
answers.share = asOwner('share', 'open', ['Title', 'Text', 'https://example.com/'])
answers.request = asOwner('notifications', 'requestPermission')
await tick()
answers.permissionAfter = ask('notifications', 'permission')
answers.show = asOwner('notifications', 'show', ['Hi', 'There'])
answers.position = asOwner('geolocation', 'currentPosition')
grants.content = 'share'
answers.notGranted = asOwner('clipboard', 'readText')
await tick()
effects.sent.sort((left, right) => JSON.stringify(left).localeCompare(JSON.stringify(right)))
console.log(JSON.stringify({ answers, effects, calls }))
";

    const WINDOW_DRIVER: &str = r#"globalThis.document = { visibilityState: 'visible', addEventListener: () => {}, querySelector: () => null }
;(0, eval)(`${await readFile('./tac-web.js', 'utf8')}\nglobalThis.TacWebApis = TacWebApis`)
const web = globalThis[Symbol.for('tachyon.tac.web')]
const ask = (call, args = []) => JSON.parse(web.host(JSON.stringify({ api: 'windowControls', call, args })))
const answers = { tabGranted: ask('granted', ['minimize']), tabMinimize: ask('minimize') }
const sent = []
globalThis.__tachyonNativeHostCall = (capability, payload) => { sent.push([capability, JSON.parse(payload)]) }
globalThis.__tachyonWindowControls = Object.freeze(['minimize', 'resize', 'title'])
answers.granted = ask('granted', ['minimize'])
answers.closeGranted = ask('granted', ['close'])
answers.minimize = ask('minimize')
answers.close = ask('close')
answers.resize = ask('resize', [1280, 800])
answers.tooSmall = ask('resize', [10, 800])
answers.title = ask('setTitle', ['Report'])
const failed = []
TacWebApis.events = { send: (owner, name, value) => failed.push([owner?.name ?? 'everyone', name, value]) }
const replies = { 'window.minimize': () => '{"error":"denied"}', 'window.title': async () => '{"ok":true}', 'window.resize': async () => { throw new Error('Native calls require the local application document.') } }
globalThis.__tachyonNativeHostCall = (capability) => replies[capability]()
web.calling({ name: 'ReportService' }, () => [ask('minimize'), ask('setTitle', ['Kept']), ask('resize', [800, 600])])
globalThis.__tachyonNativeHostCall = () => '{"ok":false}'
ask('minimize')
await new Promise((resolve) => setTimeout(resolve, 0))
failed.sort((first, second) => first[2].message < second[2].message ? -1 : 1)
console.log(JSON.stringify({ answers, sent, failed }))
"#;

    const RUST_PROMPTS: &str = r#"#[Service]
#[derive(Default)]
struct StampService {
    clipboard: Clipboard,
    share: Share,
    notifications: Notifications,
    geolocation: Geolocation,
    pasted: String,
    shared: bool,
    permission: String,
    latitude: f64,
    failure: String,
}

impl StampService {
    pub fn copy(&self, text: &str) {
        let _ = self.clipboard.write_text(text);
    }

    pub fn paste(&self) {
        let _ = self.clipboard.read_text();
    }

    pub fn tell(&self) {
        let _ = self.share.open("Title", "Text", "https://example.com/");
    }

    pub fn ask(&self) {
        let _ = self.notifications.request_permission();
    }

    pub fn notify(&self) {
        let _ = self.notifications.show("Hello", "Body");
    }

    pub fn locate(&self) {
        let _ = self.geolocation.current_position();
    }

    pub fn denied(&self) -> String {
        self.notifications.show("Hello", "Body").err().unwrap_or_default()
    }

    #[OnEvent]
    pub fn hear_clipboard(&mut self, read: ClipboardTextRead) {
        self.pasted = read.text;
    }

    #[OnEvent]
    pub fn hear_share(&mut self, finished: ShareFinished) {
        self.shared = finished == ShareFinished {};
    }

    #[OnEvent]
    pub fn hear_permission(&mut self, changed: NotificationPermissionChanged) {
        self.permission = changed.permission;
    }

    #[OnEvent]
    pub fn hear_position(&mut self, found: PositionFound) {
        self.latitude = found.latitude;
    }

    #[OnEvent]
    pub fn hear_failure(&mut self, failed: BrowserCallFailed) {
        self.failure = format!("{}.{}: {}", failed.api, failed.call, failed.message);
    }
}
"#;

    const GO_PROMPTS: &str = r#"// @Service
type StampService struct {
	// @Needs
	clipboard Clipboard
	// @Needs
	share Share
	// @Needs
	notifications Notifications
	// @Needs
	geolocation Geolocation
	Pasted     string
	Shared     bool
	Permission string
	Latitude   float64
	Failure    string
}

func (stamp *StampService) Copy(text string) {
	_ = stamp.clipboard.WriteText(text)
}

func (stamp *StampService) Paste() {
	_ = stamp.clipboard.ReadText()
}

func (stamp *StampService) Tell() {
	_ = stamp.share.Open("Title", "Text", "https://example.com/")
}

func (stamp *StampService) Ask() {
	_ = stamp.notifications.RequestPermission()
}

func (stamp *StampService) Notify() {
	_ = stamp.notifications.Show("Hello", "Body")
}

func (stamp *StampService) Locate() {
	_ = stamp.geolocation.CurrentPosition()
}

func (stamp *StampService) Denied() string {
	err := stamp.notifications.Show("Hello", "Body")
	if err == nil {
		return ""
	}
	return err.Error()
}

// @OnEvent
func (stamp *StampService) HearClipboard(read ClipboardTextRead) {
	stamp.Pasted = read.Text
}

// @OnEvent
func (stamp *StampService) HearShare(finished ShareFinished) {
	stamp.Shared = finished == ShareFinished{}
}

// @OnEvent
func (stamp *StampService) HearPermission(changed NotificationPermissionChanged) {
	stamp.Permission = changed.Permission
}

// @OnEvent
func (stamp *StampService) HearPosition(found PositionFound) {
	stamp.Latitude = found.Latitude
}

// @OnEvent
func (stamp *StampService) HearFailure(failed BrowserCallFailed) {
	stamp.Failure = failed.Api + "." + failed.Call + ": " + failed.Message
}
"#;

    const CPP_PROMPTS: &str = r#"#pragma once
#include <stdexcept>
#include <string>

class [[Service]] StampService {
public:
    [[Needs]] Clipboard& clipboard;
    [[Needs]] Share& share;
    [[Needs]] Notifications& notifications;
    [[Needs]] Geolocation& geolocation;
    std::string pasted;
    bool shared = false;
    std::string permission;
    double latitude = 0;
    std::string failure;

    void copy(std::string text) { clipboard.writeText(text); }

    void paste() { clipboard.readText(); }

    void tell() { share.open("Title", "Text", "https://example.com/"); }

    void ask() { notifications.requestPermission(); }

    void notify() { notifications.show("Hello", "Body"); }

    void locate() { geolocation.currentPosition(); }

    std::string denied() {
        try {
            notifications.show("Hello", "Body");
            return "";
        } catch (const std::runtime_error& problem) {
            return problem.what();
        }
    }

    [[OnEvent]] void hearClipboard(const ClipboardTextRead& read) { pasted = read.text; }

    [[OnEvent]] void hearShare(const ShareFinished&) { shared = true; }

    [[OnEvent]] void hearPermission(const NotificationPermissionChanged& changed) { permission = changed.permission; }

    [[OnEvent]] void hearPosition(const PositionFound& found) { latitude = found.latitude; }

    [[OnEvent]] void hearFailure(const BrowserCallFailed& failed) { failure = failed.api + "." + failed.call + ": " + failed.message; }
};
"#;

    const SWIFT_PROMPTS: &str = r#"@Service
final class StampService {
    private let clipboard = Clipboard()
    private let share = Share()
    private let notifications = Notifications()
    private let geolocation = Geolocation()
    var pasted: String = ""
    var shared: Bool = false
    var permission: String = ""
    var latitude: Double = 0
    var failure: String = ""

    func copy(_ text: String) {
        try? clipboard.writeText(text)
    }

    func paste() throws {
        try clipboard.readText()
    }

    func tell() throws {
        try share.open(title: "Title", text: "Text", url: "https://example.com/")
    }

    func ask() throws {
        try notifications.requestPermission()
    }

    func notify() throws {
        try notifications.show(title: "Hello", body: "Body")
    }

    func locate() throws {
        try geolocation.currentPosition()
    }

    func denied() -> String {
        do {
            try notifications.show(title: "Hello", body: "Body")
            return ""
        } catch {
            return String(describing: error)
        }
    }

    @OnEvent
    func hearClipboard(_ read: ClipboardTextRead) {
        pasted = read.text
    }

    @OnEvent
    func hearShare(_ finished: ShareFinished) {
        shared = true
    }

    @OnEvent
    func hearPermission(_ changed: NotificationPermissionChanged) {
        permission = changed.permission
    }

    @OnEvent
    func hearPosition(_ found: PositionFound) {
        latitude = found.latitude
    }

    @OnEvent
    func hearFailure(_ failed: BrowserCallFailed) {
        failure = failed.api + "." + failed.call + ": " + failed.message
    }
}
"#;

    const WINDOW_CALLS_DRIVER: &str = r"globalThis.document = { visibilityState: 'visible', addEventListener: () => {}, querySelector: () => null }
;(0, eval)(await readFile('./tac-web.js', 'utf8'))
const { default: StampService } = await import('./StampService.js')
const stamp = new StampService({})
const tab = { allowed: stamp.allowed(), shrink: stamp.shrink() }
const sent = []
globalThis.__tachyonNativeHostCall = async (capability, payload) => { sent.push([capability, JSON.parse(payload)]); return '{}' }
globalThis.__tachyonWindowControls = Object.freeze(['minimize', 'resize', 'title'])
const native = { allowed: stamp.allowed(), shrink: stamp.shrink(), grow: stamp.grow(), rename: stamp.rename(), shut: stamp.shut() }
console.log(JSON.stringify({ tab, native, sent }))
process.exit(0)
";

    const JAVA_WINDOW: &str = r#"@Service
class StampService {
    private final WindowControls windowControls = new WindowControls();

    boolean allowed() {
        return windowControls.granted("minimize");
    }

    String shrink() {
        return refusal(windowControls::minimize);
    }

    String shut() {
        return refusal(windowControls::close);
    }

    String grow() {
        return refusal(() -> windowControls.resize(1280, 800));
    }

    String rename() {
        return refusal(() -> windowControls.setTitle("Report"));
    }

    private String refusal(Runnable call) {
        try {
            call.run();
            return "";
        } catch (IllegalStateException refused) {
            return refused.getMessage();
        }
    }
}
"#;

    const DART_WINDOW: &str = r"@Service()
class StampService {
  @Needs()
  final WindowControls windowControls;

  bool allowed() => windowControls.granted('minimize');

  String shrink() => _refusal(() => windowControls.minimize());

  String shut() => _refusal(() => windowControls.close());

  String grow() => _refusal(() => windowControls.resize(1280, 800));

  String rename() => _refusal(() => windowControls.setTitle('Report'));

  String _refusal(void Function() call) {
    try {
      call();
      return '';
    } on StateError catch (error) {
      return error.message;
    }
  }
}
";

    const JAVA_SERVICE: &str = r#"@Service
class StampService {
    private final Clock clock = new Clock();
    private final SecureRandom secureRandom = new SecureRandom();

    double now() {
        return clock.nowMs();
    }

    String zone() {
        return clock.timeZone();
    }

    String token() {
        return secureRandom.uuid();
    }

    int count() {
        return secureRandom.bytes(16).length;
    }

    String refused() {
        try {
            secureRandom.bytes(65537);
            return "";
        } catch (IllegalStateException refusal) {
            return refusal.getMessage();
        }
    }
}
"#;

    const JAVA_LISTENER: &str = r#"@Service
class StampService {
    private final Connectivity connectivity = new Connectivity();
    private final PageVisibility pageVisibility = new PageVisibility();
    private final Preferences preferences = new Preferences();
    boolean online = false;
    boolean visible = false;
    String scheme = "";
    String language = "";

    boolean reachable() {
        return connectivity.online();
    }

    boolean shown() {
        return pageVisibility.visible();
    }

    String theme() {
        return preferences.scheme();
    }

    String motion() {
        return preferences.motion();
    }

    String locale() {
        return preferences.language();
    }

    @OnEvent
    void connectivityChanged(ConnectivityChanged changed) {
        online = changed.online();
    }

    @OnEvent
    void visibilityChanged(VisibilityChanged changed) {
        visible = changed.visible();
    }

    @OnEvent
    void preferencesChanged(PreferencesChanged changed) {
        scheme = changed.scheme();
        language = changed.language();
    }
}
"#;

    const JAVA_PROMPTS: &str = r#"@Service
class StampService {
    private final Clipboard clipboard = new Clipboard();
    private final Share share = new Share();
    private final Notifications notifications = new Notifications();
    private final Geolocation geolocation = new Geolocation();
    String pasted = "";
    boolean shared = false;
    String permission = "";
    double latitude = 0;
    String failure = "";

    void copy(String text) {
        clipboard.writeText(text);
    }

    void paste() {
        clipboard.readText();
    }

    void tell() {
        share.open("Title", "Text", "https://example.com/");
    }

    void ask() {
        notifications.requestPermission();
    }

    void notifyPage() {
        notifications.show("Hello", "Body");
    }

    void locate() {
        geolocation.currentPosition();
    }

    String denied() {
        try {
            notifications.show("Hello", "Body");
            return "";
        } catch (IllegalStateException refusal) {
            return refusal.getMessage();
        }
    }

    @OnEvent
    void hearClipboard(ClipboardTextRead read) {
        pasted = read.text();
    }

    @OnEvent
    void hearShare(ShareFinished finished) {
        shared = true;
    }

    @OnEvent
    void hearPermission(NotificationPermissionChanged changed) {
        permission = changed.permission();
    }

    @OnEvent
    void hearPosition(PositionFound found) {
        latitude = found.latitude();
    }

    @OnEvent
    void hearFailure(BrowserCallFailed failed) {
        failure = failed.api() + "." + failed.call() + ": " + failed.message();
    }
}
"#;

    const CSHARP_WINDOW: &str = r#"[Service]
public class StampService
{
    private readonly WindowControls windowControls = new();

    public bool Allowed(string control) => windowControls.Granted(control);

    public string Shrink() => Attempt(() => windowControls.Minimize());

    public string Shut() => Attempt(() => windowControls.Close());

    public string Rename(string title) => Attempt(() => windowControls.SetTitle(title));

    private static string Attempt(System.Action control)
    {
        try
        {
            control();
            return "sent";
        }
        catch (System.InvalidOperationException error)
        {
            return error.Message;
        }
    }
}
"#;

    const WINDOW_SERVICE_DRIVER: &str = r"globalThis.document = { visibilityState: 'visible', addEventListener: () => {}, querySelector: () => null }
;(0, eval)(await readFile('./tac-web.js', 'utf8'))
const { default: StampService } = await import('./StampService.js')
const stamp = new StampService({})
const tab = { granted: stamp.allowed('minimize'), minimize: stamp.shrink() }
const sent = []
globalThis.__tachyonNativeHostCall = (capability, payload) => { sent.push([capability, JSON.parse(payload)]) }
globalThis.__tachyonWindowControls = Object.freeze(['minimize', 'title'])
const app = { granted: stamp.allowed('minimize'), closeGranted: stamp.allowed('close'), minimize: stamp.shrink(), close: stamp.shut(), title: stamp.rename('Report') }
console.log(JSON.stringify({ tab, app, sent }))
process.exit(0)
";

    const CSHARP_PROMPTS: &str = r#"[Service]
public class StampService
{
    private readonly Clipboard clipboard = new();
    private readonly Share share = new();
    private readonly Notifications notifications = new();
    private readonly Geolocation geolocation = new();
    public string Pasted = "";
    public bool Shared = false;
    public string Permission = "";
    public double Latitude = 0;
    public string Failure = "";

    public void Copy(string text) => clipboard.WriteText(text);

    public void Paste() => clipboard.ReadText();

    public void Tell() => share.Open("Title", "Text", "https://example.com/");

    public void Ask() => notifications.RequestPermission();

    public void Notify() => notifications.Show("Hello", "Body");

    public void Locate() => geolocation.CurrentPosition();

    public string Denied()
    {
        try
        {
            notifications.Show("Hello", "Body");
            return "";
        }
        catch (System.InvalidOperationException error)
        {
            return error.Message;
        }
    }

    [OnEvent]
    public void HearClipboard(ClipboardTextRead read)
    {
        Pasted = read.Text;
    }

    [OnEvent]
    public void HearShare(ShareFinished finished)
    {
        Shared = finished == new ShareFinished();
    }

    [OnEvent]
    public void HearPermission(NotificationPermissionChanged changed)
    {
        Permission = changed.Permission;
    }

    [OnEvent]
    public void HearPosition(PositionFound found)
    {
        Latitude = found.Latitude;
    }

    [OnEvent]
    public void HearFailure(BrowserCallFailed failed)
    {
        Failure = $"{failed.Api}.{failed.Call}: {failed.Message}";
    }
}
"#;

    const DART_PROMPTS: &str = r"@Service()
class StampService {
  @Needs()
  final Clipboard clipboard;
  @Needs()
  final Share share;
  @Needs()
  final Notifications notifications;
  @Needs()
  final Geolocation geolocation;
  String pasted = '';
  bool shared = false;
  String permission = '';
  double latitude = 0;
  String failure = '';

  void copy(String text) => clipboard.writeText(text);

  void paste() => clipboard.readText();

  void tell() => share.open('Title', 'Text', 'https://example.com/');

  void ask() => notifications.requestPermission();

  void notify() => notifications.show('Hello', 'Body');

  void locate() => geolocation.currentPosition();

  String denied() {
    try {
      notifications.show('Hello', 'Body');
      return '';
    } on StateError catch (error) {
      return error.message;
    }
  }

  @OnEvent
  void hearClipboard(ClipboardTextRead read) {
    pasted = read.text;
  }

  @OnEvent
  void hearShare(ShareFinished finished) {
    shared = true;
  }

  @OnEvent
  void hearPermission(NotificationPermissionChanged changed) {
    permission = changed.permission;
  }

  @OnEvent
  void hearPosition(PositionFound found) {
    latitude = found.latitude;
  }

  @OnEvent
  void hearFailure(BrowserCallFailed failed) {
    failure = '${failed.api}.${failed.call}: ${failed.message}';
  }
}
";

    const RUBY_PROMPTS: &str = r##"#[Service]
class StampService
  attr_accessor :pasted, :shared, :permission, :latitude, :failure

  def initialize
    @pasted = ""
    @shared = false
    @permission = ""
    @latitude = 0.0
    @failure = ""
  end

  def copy(text)
    Clipboard.new.write_text(text)
  end

  def paste
    Clipboard.new.read_text
  end

  def tell
    Share.new.open("Title", "Text", "https://example.com/")
  end

  def ask
    Notifications.new.request_permission
  end

  def notify
    Notifications.new.show("Hello", "Body")
  end

  def locate
    Geolocation.new.current_position
  end

  def denied
    Notifications.new.show("Hello", "Body")
    ""
  rescue RuntimeError => error
    error.message
  end

  # @param read [ClipboardTextRead]
  #[OnEvent]
  def hear_clipboard(read)
    @pasted = read.text
  end

  # @param finished [ShareFinished]
  #[OnEvent]
  def hear_share(finished)
    @shared = finished.is_a?(ShareFinished)
  end

  # @param changed [NotificationPermissionChanged]
  #[OnEvent]
  def hear_permission(changed)
    @permission = changed.permission
  end

  # @param found [PositionFound]
  #[OnEvent]
  def hear_position(found)
    @latitude = found.latitude
  end

  # @param failed [BrowserCallFailed]
  #[OnEvent]
  def hear_failure(failed)
    @failure = "#{failed.api}.#{failed.call}: #{failed.message}"
  end
end
"##;

    const PROMPTS_DRIVER: &str = r";(0, eval)(`${await readFile('./tac-web.js', 'utf8')}\nglobalThis.TacWebApis = TacWebApis`)
const { default: TacApplicationEvents } = await import('./application-events.mjs')
const { default: StampService, __tachyon_event_plan__: plan } = await import('./StampService.js')
__GRANT_STUBS__
const bus = new TacApplicationEvents({ changed: () => {}, failed: () => { throw new Error('Event delivery failed') } })
TacWebApis.events = { publish: (name, value) => bus.publish(name, value), send: (owner, name, value) => bus.send(owner, name, value) }
const other = { heard: [], hearClipboard(value) { this.heard.push(value) } }
bus.attach(other, { listeners: [{ method: 'hearClipboard', event: 'ClipboardTextRead' }] }, {})
const stamp = new StampService({})
bus.attach(stamp, plan.types[0], { applicationEventPublisher: null })
await bus.initialize(stamp)
const denied = stamp.denied()
stamp.copy('refused')
stamp.paste()
stamp.tell()
stamp.ask()
stamp.locate()
Notification.permission = 'granted'
stamp.notify()
await new Promise((resolve) => setTimeout(resolve, 0))
console.log(JSON.stringify({ denied, pasted: stamp.pasted, shared: stamp.shared, permission: stamp.permission, latitude: stamp.latitude, failure: stamp.failure, shown: effects.shown, other: other.heard }))
process.exit(0)
";

    const EVENTS_DRIVER: &str = ";(0, eval)(await readFile('./tac-web.js', 'utf8'))
const watched = {}
const { default: TacApplicationEvents } = await import('./application-events.mjs')
const { default: StampService, __tachyon_event_plan__: plan } = await import('./StampService.js')
const bus = new TacApplicationEvents({ changed: () => {}, failed: () => { throw new Error('Event delivery failed') } })
const stamp = new StampService({})
bus.attach(stamp, plan.types[0], { applicationEventPublisher: null })
await bus.initialize(stamp)
__BROWSER_STUBS__
bus.publish('ConnectivityChanged', { online: true })
bus.publish('VisibilityChanged', { visible: true })
bus.publish('PreferencesChanged', { scheme: 'light', motion: 'reduce', language: 'de' })
const heard = { online: stamp.online, visible: stamp.visible, scheme: stamp.scheme, language: stamp.language }
const read = { reachable: stamp.reachable(), shown: stamp.shown(), theme: stamp.theme(), motion: stamp.motion(), locale: stamp.locale() }
console.log(JSON.stringify({ heard, read }))
process.exit(0)
";

    const EVENTS_RUNTIME: &str = concat!(
        include_str!("../template/application-events.js"),
        "\nexport default TacApplicationEvents\n"
    );

    const FILE_FETCH: &str =
        "globalThis.fetch = async (url) => new Response(await readFile(url))\n";

    const SERVICE_DRIVER: &str = ";(0, eval)(await readFile('./tac-web.js', 'utf8'))\n\
         const { default: StampService } = await import('./StampService.js')\n\
         const stamp = new StampService({})\n\
         const before = Date.now()\n\
         const report = { before, now: stamp.now(), zone: stamp.zone(), token: stamp.token(), count: stamp.count(), refused: stamp.refused(), keys: Object.keys(stamp) }\n\
         report.after = Date.now()\n\
         console.log(JSON.stringify(report))\n\
         process.exit(0)\n";

    fn node_available() -> bool {
        NodeDriver::available()
    }

    fn rust_web_target() -> bool {
        let Ok(output) = Command::new("rustc")
            .args([
                "--print",
                "target-libdir",
                "--target",
                crate::native::RustCompanion::WEB_TARGET,
            ])
            .output()
        else {
            return false;
        };
        Path::new(String::from_utf8_lossy(&output.stdout).trim()).is_dir()
    }

    fn write(root: &Path, relative: &str, bytes: &[u8]) -> std::path::PathBuf {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        std::fs::write(&path, bytes).expect("write");
        path
    }

    fn run(root: &Path, driver: &str) -> serde_json::Value {
        let script = format!("import {{ readFile }} from 'node:fs/promises'\n{driver}");
        Self::write(root, "drive.mjs", script.as_bytes());
        Self::write(root, "tac-web.js", Self::RUNTIME.as_bytes());
        let mut command = NodeDriver::command();
        command.arg("drive.mjs").current_dir(root);
        let output = NodeDriver::output_within(&mut command, Self::DRIVER_DEADLINE)
            .expect("node drive.mjs within its deadline");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success(),
            "{stdout}{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_str(stdout.lines().last().unwrap_or_default()).expect("report")
    }

    fn assert_now(report: &serde_json::Value) {
        let now = report["now"].as_f64().expect("now");
        let before = report["before"].as_f64().expect("before");
        let after = report["after"].as_f64().expect("after");
        assert!(now >= before && now <= after, "{report}");
    }

    async fn publish(root: &Path, language: WebLanguage, extension: &str, source: &str) {
        let profile = crate::BuildProfile::Release;
        Self::publish_with(root, language, (extension, source), profile).await;
    }

    async fn publish_with(
        root: &Path,
        language: WebLanguage,
        (extension, source): (&str, &str),
        profile: crate::BuildProfile,
    ) {
        let relative = format!("client/services/StampService.{extension}");
        let path = Self::write(root, &relative, source.as_bytes());
        let services = [(
            String::from("stamp"),
            String::from("StampService"),
            language,
            path,
        )];
        let jobs = super::BuildJobs::new(1);
        let published = super::build_all(root, &services, &jobs, profile)
            .await
            .expect("build");
        for (name, bytes) in published.files {
            Self::write(root, &name, &bytes);
        }
    }

    fn cpp_available() -> bool {
        yckr_core::program_probe::ProgramProbe::answers("em++", "--version")
    }

    fn assert_stamp(report: &serde_json::Value) {
        Self::assert_now(report);
        assert!(
            report["zone"].as_str().is_some_and(|zone| !zone.is_empty()),
            "{report}"
        );
        Self::assert_uuid(&report["token"]);
        assert_eq!(report["count"], 16, "{report}");
        assert_eq!(report["refused"], "SecureRandom gives 0 to 65536 bytes.");
        assert_eq!(report["keys"], serde_json::json!([]), "{report}");
    }

    fn dart_available() -> bool {
        Command::new("dart")
            .arg("--version")
            .output()
            .is_ok_and(|output| output.status.success())
    }

    async fn publish_dart(root: &Path, source: &str) {
        let path = Self::write(root, "client/services/StampService.dart", source.as_bytes());
        let services = [("StampService", path.as_path())];
        let instances = std::collections::BTreeSet::from([String::from("stamp")]);
        let modules =
            crate::tac_dart::build_all(root, &services, &instances, crate::BuildProfile::Release)
                .await
                .expect("build");
        for (name, bytes) in modules {
            Self::write(root, &name, &bytes);
        }
        Self::write(root, "package.json", b"{\"type\":\"module\"}");
    }

    fn assert_heard(root: &Path, fetches_files: bool) {
        Self::write(
            root,
            "application-events.mjs",
            Self::EVENTS_RUNTIME.as_bytes(),
        );
        let events = Self::EVENTS_DRIVER.replace("__BROWSER_STUBS__", Self::BROWSER_STUBS);
        let driver = if fetches_files {
            format!("{}{events}", Self::FILE_FETCH)
        } else {
            events
        };
        let report = Self::run(root, &driver);
        assert_eq!(
            report["heard"],
            serde_json::json!({"online": true, "visible": true, "scheme": "light", "language": "de"})
        );
        assert_eq!(
            report["read"],
            serde_json::json!({"reachable": false, "shown": false, "theme": "dark", "motion": "no-preference", "locale": "fr"})
        );
    }

    const FILES_RUNTIME: &str = concat!(
        include_str!("../template/tac-random-id.js"),
        "\n",
        include_str!("../template/tac-sha256.js"),
        "\n",
        include_str!("../template/tac-transfer.js"),
        "\n",
        include_str!("../template/tac-files.js")
    );

    const FILES_DRIVER: &str = r#"Object.defineProperty(globalThis.crypto, 'randomUUID', { configurable: true, value: undefined })
const inputs = []
const uploads = []
const grants = { content: 'files' }
globalThis.location = new URL('https://app.example.com/notes')
globalThis.document = { visibilityState: 'visible', addEventListener: () => {}, querySelector: (selector) => selector === 'meta[name="tachyon-browser-apis"]' ? grants : null, createElement: () => ({ handlers: {}, files: [], addEventListener(name, handler) { this.handlers[name] = handler }, click() { inputs.push(this) } }) }
Object.defineProperty(globalThis, 'navigator', { configurable: true, value: { onLine: true, language: 'en', userActivation: { isActive: true } } })
const loadFile = globalThis.fetch
globalThis.fetch = async (url, init) => { if (!init?.method) return loadFile(url); uploads.push([init.method, url, init.headers]); return new Response('stored', { status: 201 }) }
;(0, eval)(await readFile('./tac-files.js', 'utf8'))
;(0, eval)(`${await readFile('./tac-web.js', 'utf8')}\nglobalThis.TacWebApis = TacWebApis`)
const { default: TacApplicationEvents } = await import('./application-events.mjs')
const { default: StampService, __tachyon_event_plan__: plan } = await import('./StampService.js')
const bus = new TacApplicationEvents({ changed: () => {}, failed: () => { throw new Error('Event delivery failed') } })
TacWebApis.events = { publish: (name, value) => bus.publish(name, value), send: (owner, name, value) => bus.send(owner, name, value) }
const stamp = new StampService({})
bus.attach(stamp, plan.types[0], { applicationEventPublisher: null })
await bus.initialize(stamp)
const settle = async () => { for (let round = 0; round < 20; round += 1) await new Promise((resolve) => setTimeout(resolve, 0)) }
stamp.choose()
inputs[0].files = [new File(['abc'], 'a.txt', { type: 'text/plain' })]
inputs[0].handlers.change()
await settle()
stamp.store()
stamp.peek()
await settle()
console.log(JSON.stringify({ name: stamp.name, media: stamp.media, data: stamp.data, status: stamp.status, upload: String(stamp.upload).length, uploads }))
process.exit(0)
"#;

    const RUST_FILES: &str = r#"#[Service]
#[derive(Default)]
struct StampService {
    files: Files,
    name: String,
    media: String,
    data: String,
    status: f64,
    upload: String,
    chosen: String,
}

impl StampService {
    pub fn choose(&self) {
        let _ = self.files.pick(".txt", false);
    }

    pub fn store(&mut self) {
        let headers = "content-type: text/plain";
        self.upload = self.files.upload(&self.chosen, "PUT", "/uploads", headers).unwrap_or_default();
    }

    pub fn peek(&self) {
        let _ = self.files.read(&self.chosen, 0, 3);
    }

    #[OnEvent]
    pub fn hear_picked(&mut self, picked: FilePicked) {
        self.name = picked.name;
        self.media = picked.media;
        self.chosen = picked.id;
    }

    #[OnEvent]
    pub fn hear_chunk(&mut self, chunk: FileChunkRead) {
        self.data = chunk.data;
    }

    #[OnEvent]
    pub fn hear_upload(&mut self, finished: UploadFinished) {
        self.status = finished.status;
    }
}
"#;

    const GO_FILES: &str = r#"// @Service
type StampService struct {
	// @Needs
	files  Files
	Name   string
	Media  string
	Data   string
	Status float64
	Upload string
	Chosen string
}

func (stamp *StampService) Choose() {
	_ = stamp.files.Pick(".txt", false)
}

func (stamp *StampService) Store() {
	stamp.Upload, _ = stamp.files.Upload(stamp.Chosen, "PUT", "/uploads", "content-type: text/plain")
}

func (stamp *StampService) Peek() {
	_ = stamp.files.Read(stamp.Chosen, 0, 3)
}

// @OnEvent
func (stamp *StampService) HearPicked(picked FilePicked) {
	stamp.Name = picked.Name
	stamp.Media = picked.Media
	stamp.Chosen = picked.Id
}

// @OnEvent
func (stamp *StampService) HearChunk(chunk FileChunkRead) {
	stamp.Data = chunk.Data
}

// @OnEvent
func (stamp *StampService) HearUpload(finished UploadFinished) {
	stamp.Status = finished.Status
}
"#;

    const CPP_FILES: &str = r#"#pragma once
#include <string>

class [[Service]] StampService {
public:
    [[Needs]] Files& files;
    std::string name;
    std::string media;
    std::string data;
    double status = 0;
    std::string upload;
    std::string chosen;

    void choose() { files.pick(".txt", false); }

    void store() { upload = files.upload(chosen, "PUT", "/uploads", "content-type: text/plain"); }

    void peek() { files.read(chosen, 0, 3); }

    [[OnEvent]] void hearPicked(const FilePicked& picked) {
        name = picked.name;
        media = picked.media;
        chosen = picked.id;
    }

    [[OnEvent]] void hearChunk(const FileChunkRead& chunk) { data = chunk.data; }

    [[OnEvent]] void hearUpload(const UploadFinished& finished) { status = finished.status; }
};
"#;

    const SWIFT_FILES: &str = r#"@Service
final class StampService {
    private let files = Files()
    var name: String = ""
    var media: String = ""
    var data: String = ""
    var status: Double = 0
    var upload: String = ""
    var chosen: String = ""

    func choose() throws {
        try files.pick(accept: ".txt", multiple: false)
    }

    func store() throws {
        upload = try files.upload(id: chosen, method: "PUT", url: "/uploads", headers: "content-type: text/plain")
    }

    func peek() throws {
        try files.read(id: chosen, offset: 0, count: 3)
    }

    @OnEvent
    func hearPicked(_ picked: FilePicked) {
        name = picked.name
        media = picked.media
        chosen = picked.id
    }

    @OnEvent
    func hearChunk(_ chunk: FileChunkRead) {
        data = chunk.data
    }

    @OnEvent
    func hearUpload(_ finished: UploadFinished) {
        status = finished.status
    }
}
"#;

    const JAVA_FILES: &str = r#"@Service
class StampService {
    private final Files files = new Files();
    String name = "";
    String media = "";
    String data = "";
    double status = 0;
    String upload = "";
    String chosen = "";

    void choose() {
        files.pick(".txt", false);
    }

    void store() {
        upload = files.upload(chosen, "PUT", "/uploads", "content-type: text/plain");
    }

    void peek() {
        files.read(chosen, 0, 3);
    }

    @OnEvent
    void hearPicked(FilePicked picked) {
        name = picked.name();
        media = picked.media();
        chosen = picked.id();
    }

    @OnEvent
    void hearChunk(FileChunkRead chunk) {
        data = chunk.data();
    }

    @OnEvent
    void hearUpload(UploadFinished finished) {
        status = finished.status();
    }
}
"#;

    const CSHARP_FILES: &str = r#"[Service]
public class StampService
{
    private readonly Files files = new();
    public string Name = "";
    public string Media = "";
    public string Data = "";
    public double Status = 0;
    public string Upload = "";
    public string Chosen = "";

    public void Choose() => files.Pick(".txt", false);

    public void Store() => Upload = files.Upload(Chosen, "PUT", "/uploads", "content-type: text/plain");

    public void Peek() => files.Read(Chosen, 0, 3);

    [OnEvent]
    public void HearPicked(FilePicked picked)
    {
        Name = picked.Name;
        Media = picked.Media;
        Chosen = picked.Id;
    }

    [OnEvent]
    public void HearChunk(FileChunkRead chunk)
    {
        Data = chunk.Data;
    }

    [OnEvent]
    public void HearUpload(UploadFinished finished)
    {
        Status = finished.Status;
    }
}
"#;

    const DART_FILES: &str = r"@Service()
class StampService {
  @Needs()
  final Files files;
  String name = '';
  String media = '';
  String data = '';
  double status = 0;
  String upload = '';
  String chosen = '';

  void choose() => files.pick('.txt', false);

  void store() {
    upload = files.upload(chosen, 'PUT', '/uploads', 'content-type: text/plain');
  }

  void peek() => files.read(chosen, 0, 3);

  @OnEvent
  void hearPicked(FilePicked picked) {
    name = picked.name;
    media = picked.media;
    chosen = picked.id;
  }

  @OnEvent
  void hearChunk(FileChunkRead chunk) {
    data = chunk.data;
  }

  @OnEvent
  void hearUpload(UploadFinished finished) {
    status = finished.status;
  }
}
";

    const RUBY_FILES: &str = r#"#[Service]
class StampService
  attr_accessor :name, :media, :data, :status, :upload, :chosen

  def initialize
    @name = ""
    @media = ""
    @data = ""
    @status = 0.0
    @upload = ""
    @chosen = ""
  end

  def choose
    Files.new.pick(".txt", false)
  end

  def store
    @upload = Files.new.upload(@chosen, "PUT", "/uploads", "content-type: text/plain")
  end

  def peek
    Files.new.read(@chosen, 0, 3)
  end

  # @param picked [FilePicked]
  #[OnEvent]
  def hear_picked(picked)
    @name = picked.name
    @media = picked.media
    @chosen = picked.id
  end

  # @param chunk [FileChunkRead]
  #[OnEvent]
  def hear_chunk(chunk)
    @data = chunk.data
  end

  # @param finished [UploadFinished]
  #[OnEvent]
  def hear_upload(finished)
    @status = finished.status
  end
end
"#;

    const LUA_FILES: &str = r#"-- @Service
---@class StampService
StampService = {
  ---@type string
  name = "",
  ---@type string
  media = "",
  ---@type string
  data = "",
  ---@type number
  status = 0.0,
  ---@type string
  upload = "",
  ---@type string
  chosen = "",
}

---@return nil
function StampService:choose()
  Files:pick(".txt", false)
end

---@return nil
function StampService:store()
  self.upload = Files:upload(self.chosen, "PUT", "/uploads", "content-type: text/plain")
end

---@return nil
function StampService:peek()
  Files:read(self.chosen, 0, 3)
end

---@param picked FilePicked
---@return nil
-- @OnEvent
function StampService:hear_picked(picked)
  self.name = picked.name
  self.media = picked.media
  self.chosen = picked.id
end

---@param chunk FileChunkRead
---@return nil
-- @OnEvent
function StampService:hear_chunk(chunk)
  self.data = chunk.data
end

---@param finished UploadFinished
---@return nil
-- @OnEvent
function StampService:hear_upload(finished)
  self.status = finished.status
end
"#;

    fn assert_files_answered(root: &Path, fetches_files: bool) {
        Self::write(
            root,
            "application-events.mjs",
            Self::EVENTS_RUNTIME.as_bytes(),
        );
        Self::write(root, "tac-files.js", Self::FILES_RUNTIME.as_bytes());
        let driver = if fetches_files {
            format!("{}{}", Self::FILE_FETCH, Self::FILES_DRIVER)
        } else {
            String::from(Self::FILES_DRIVER)
        };
        let report = Self::run(root, &driver);
        assert_eq!(
            report,
            serde_json::json!({
                "name": "a.txt",
                "media": "text/plain",
                "data": "YWJj",
                "status": 201,
                "upload": 36,
                "uploads": [["PUT", "https://app.example.com/uploads", { "content-type": "text/plain" }]],
            })
        );
    }

    fn assert_answered(root: &Path, fetches_files: bool) {
        Self::assert_answered_by(root, fetches_files, Self::PROMPTS_DRIVER);
    }

    fn assert_answered_by(root: &Path, fetches_files: bool, driver: &str) {
        Self::write(
            root,
            "application-events.mjs",
            Self::EVENTS_RUNTIME.as_bytes(),
        );
        let prompts = driver.replace("__GRANT_STUBS__", Self::GRANT_STUBS);
        let driver = if fetches_files {
            format!("{}{prompts}", Self::FILE_FETCH)
        } else {
            prompts
        };
        let report = Self::run(root, &driver);
        assert_eq!(
            report,
            serde_json::json!({
                "denied": "Notifications are not allowed. Call requestPermission first.",
                "pasted": "from the clipboard",
                "shared": true,
                "permission": "granted",
                "latitude": 48.85,
                "failure": "clipboard.writeText: Write denied",
                "shown": [["Hello", "Body"]],
                "other": [],
            })
        );
    }

    fn assert_window_calls(root: &Path) {
        let driver = format!("{}{}", Self::FILE_FETCH, Self::WINDOW_CALLS_DRIVER);
        let report = Self::run(root, &driver);
        assert_eq!(
            report["tab"],
            serde_json::json!({"allowed": false, "shrink": "The minimize window control needs the native app window."}),
            "{report}"
        );
        assert_eq!(
            report["native"],
            serde_json::json!({
                "allowed": true,
                "shrink": "",
                "grow": "",
                "rename": "",
                "shut": "The close window control is not granted. Add \"close\" to tac.application.window.controls in client/manifest.json.",
            }),
            "{report}"
        );
        assert_eq!(
            report["sent"],
            serde_json::json!([
                ["window.minimize", {}],
                ["window.resize", {"width": 1280, "height": 800}],
                ["window.title", {"title": "Report"}],
            ]),
            "{report}"
        );
    }

    fn assert_uuid(value: &serde_json::Value) {
        let text = value.as_str().expect("uuid");
        assert_eq!(text.len(), 36, "{text}");
        assert_eq!(&text[14..15], "4", "{text}");
        assert!("89ab".contains(&text[19..20]), "{text}");
    }
}

#[test]
fn the_page_runtime_stays_within_its_size_budget() {
    assert!(
        WebApis::RUNTIME.len() <= WebApis::MOST_RUNTIME_BYTES,
        "tac-web.js has {} bytes",
        WebApis::RUNTIME.len()
    );
}

#[test]
fn the_page_runtime_answers_clock_and_secure_random_calls() {
    if !WebApis::node_available() {
        eprintln!("skipping: node is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("root");
    let report = WebApis::run(root.path(), WebApis::RUNTIME_DRIVER);
    WebApis::assert_now(&report);
    assert!(report["monotonic"].as_f64().is_some(), "{report}");
    assert!(
        report["zone"].as_str().is_some_and(|zone| !zone.is_empty()),
        "{report}"
    );
    assert_eq!(
        report["bytes"].as_array().map(Vec::len),
        Some(16),
        "{report}"
    );
    WebApis::assert_uuid(&report["uuid"]);
    assert_eq!(report["tooMany"], "SecureRandom gives 0 to 65536 bytes.");
    assert_eq!(
        report["unknown"],
        "Tachyon has no browser call named 'clipboard.constructor'."
    );
    assert_eq!(
        report["inherited"],
        "Tachyon has no browser call named 'clock.toString'."
    );
    assert!(report["broken"].is_string(), "{report}");
    assert_eq!(
        report["resources"],
        serde_json::json!(["function", "function"])
    );
}

#[test]
fn the_page_runtime_answers_and_watches_connectivity_visibility_and_preferences() {
    if !WebApis::node_available() {
        eprintln!("skipping: node is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("root");
    let driver = WebApis::WATCH_DRIVER.replace("__BROWSER_STUBS__", WebApis::BROWSER_STUBS);
    let report = WebApis::run(root.path(), &driver);
    assert_eq!(
        report["values"],
        serde_json::json!({"online": false, "visible": false, "scheme": "dark", "motion": "no-preference", "language": "fr"})
    );
    assert_eq!(
        report["published"],
        serde_json::json!([
            ["ConnectivityChanged", {"online": false}],
            ["VisibilityChanged", {"visible": false}],
            ["ApplicationStateChanged", {"state": "background"}],
            ["PreferencesChanged", {"scheme": "dark", "motion": "no-preference", "language": "fr"}],
            ["ConnectivityChanged", {"online": true}],
            ["VisibilityChanged", {"visible": true}],
            ["ApplicationStateChanged", {"state": "foreground"}],
            ["PreferencesChanged", {"scheme": "light", "motion": "no-preference", "language": "fr"}],
        ])
    );
    assert_eq!(
        report["watched"],
        serde_json::json!([
            "(prefers-color-scheme: dark):change",
            "(prefers-reduced-motion: reduce):change",
            "document:visibilitychange",
            "window:languagechange",
            "window:offline",
            "window:online",
            "window:tac.application.state",
        ])
    );
}

#[test]
fn the_page_runtime_grants_checks_gestures_and_answers_its_caller_with_events() {
    if !WebApis::node_available() {
        eprintln!("skipping: node is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("root");
    let driver = WebApis::GRANTS_DRIVER.replace("__GRANT_STUBS__", WebApis::GRANT_STUBS);
    let report = WebApis::run(root.path(), &driver);
    let answers = &report["answers"];
    for started in [
        "write",
        "refusedWrite",
        "read",
        "share",
        "request",
        "position",
        "show",
        "locateWithoutGesture",
    ] {
        assert_eq!(
            answers[started],
            serde_json::json!({"value": null}),
            "{started}: {report}"
        );
    }
    assert_eq!(answers["permission"]["value"], "default");
    assert_eq!(
        answers["early"]["error"],
        "Notifications are not allowed. Call requestPermission first."
    );
    assert_eq!(
        answers["noGesture"]["error"],
        "The clipboard browser API needs a user action. Call it from a click or key handler."
    );
    assert_eq!(
        answers["notGranted"]["error"],
        "The clipboard browser API is not granted. Add \"clipboard\" to tac.browserApis in client/manifest.json."
    );
    assert_eq!(
        answers["permissionNotGranted"]["error"],
        "The notifications browser API is not granted. Add \"notifications\" to tac.browserApis in client/manifest.json."
    );
    let effects = &report["effects"];
    assert_eq!(effects["written"], serde_json::json!(["copied"]));
    assert_eq!(effects["shown"], serde_json::json!([["Hello", "Body"]]));
    assert_eq!(
        effects["shared"],
        serde_json::json!({"title": "Title", "text": "Text", "url": "https://example.com/"})
    );
    assert_eq!(effects["timeout"], 10000);
    let position = serde_json::json!({"latitude": 48.85, "longitude": 2.35, "accuracy": 12, "timestamp": 1_700_000_000_000_u64});
    assert_eq!(
        effects["sent"],
        serde_json::json!([
            ["caller", "BrowserCallFailed", {"api": "clipboard", "call": "writeText", "message": "Write denied"}],
            ["caller", "ClipboardTextRead", {"text": "from the clipboard"}],
            ["caller", "ShareFinished", {}],
            ["caller", "NotificationPermissionChanged", {"permission": "granted"}],
            ["everyone", "PositionFound", position],
            ["everyone", "PositionFound", position],
        ])
    );
}

#[test]
fn the_page_runtime_sends_bridged_browser_apis_to_the_native_host_and_keeps_web_answers() {
    if !WebApis::node_available() {
        eprintln!("skipping: node is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("root");
    let driver = WebApis::BRIDGE_DRIVER.replace("__GRANT_STUBS__", WebApis::GRANT_STUBS);
    let report = WebApis::run(root.path(), &driver);
    let answers = &report["answers"];
    assert_eq!(answers["permissionBefore"]["value"], "denied");
    assert_eq!(
        answers["early"]["error"],
        "Notifications are not allowed. Call requestPermission first."
    );
    assert_eq!(answers["permissionAfter"]["value"], "granted");
    for started in [
        "write", "refused", "read", "share", "request", "show", "position",
    ] {
        assert_eq!(
            answers[started],
            serde_json::json!({"value": null}),
            "{started}: {report}"
        );
    }
    assert_eq!(
        answers["notGranted"]["error"],
        "The clipboard browser API is not granted. Add \"clipboard\" to tac.browserApis in client/manifest.json."
    );
    assert_eq!(
        report["calls"],
        serde_json::json!([
            ["browserApi.clipboard.writeText", {"text": "copied"}],
            ["browserApi.clipboard.writeText", {"text": "refused"}],
            ["browserApi.clipboard.readText", {}],
            ["browserApi.notifications.requestPermission", {}],
            ["browserApi.notifications.show", {"title": "Hi", "body": "There"}],
            ["browserApi.geolocation.currentPosition", {"timeout": 10000}],
        ])
    );
    let effects = &report["effects"];
    assert_eq!(effects["written"], serde_json::json!([]));
    assert_eq!(effects["shown"], serde_json::json!([]));
    assert_eq!(
        effects["shared"],
        serde_json::json!({"title": "Title", "text": "Text", "url": "https://example.com/"})
    );
    assert_eq!(
        effects["sent"],
        serde_json::json!([
            ["caller", "BrowserCallFailed", {"api": "clipboard", "call": "writeText", "message": "Host denied"}],
            ["caller", "ClipboardTextRead", {"text": "from the host"}],
            ["caller", "NotificationPermissionChanged", {"permission": "granted"}],
            ["caller", "PositionFound", {"latitude": 1, "longitude": 2, "accuracy": 3, "timestamp": 4}],
            ["caller", "ShareFinished", {}],
        ])
    );
}

#[test]
fn the_page_runtime_sends_only_granted_window_controls_to_the_native_host() {
    if !WebApis::node_available() {
        eprintln!("skipping: node is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("root");
    let report = WebApis::run(root.path(), WebApis::WINDOW_DRIVER);
    let answers = &report["answers"];
    assert_eq!(answers["tabGranted"], serde_json::json!({"value": false}));
    assert_eq!(
        answers["tabMinimize"]["error"],
        "The minimize window control needs the native app window."
    );
    assert_eq!(answers["granted"], serde_json::json!({"value": true}));
    assert_eq!(answers["closeGranted"], serde_json::json!({"value": false}));
    for sent in ["minimize", "resize", "title"] {
        assert_eq!(
            answers[sent],
            serde_json::json!({"value": null}),
            "{sent}: {report}"
        );
    }
    assert_eq!(
        answers["close"]["error"],
        "The close window control is not granted. Add \"close\" to tac.application.window.controls in client/manifest.json."
    );
    assert_eq!(
        answers["tooSmall"]["error"],
        "A window size is a whole number from 64 to 16384."
    );
    assert_eq!(
        report["sent"],
        serde_json::json!([
            ["window.minimize", {}],
            ["window.resize", {"width": 1280, "height": 800}],
            ["window.title", {"title": "Report"}],
        ])
    );
    let failure = |owner: &str, call: &str, message: &str| serde_json::json!([owner, "BrowserCallFailed", {"api": "windowControls", "call": call, "message": message}]);
    assert_eq!(
        report["failed"],
        serde_json::json!([
            failure(
                "ReportService",
                "resize",
                "Native calls require the local application document."
            ),
            failure("everyone", "minimize", "The native host refused the call."),
            failure("ReportService", "minimize", "denied"),
        ]),
        "{report}"
    );
}

#[tokio::test]
async fn a_go_web_service_reads_the_clock_and_secure_random_from_the_page() {
    let go = Command::new("go")
        .arg("version")
        .output()
        .is_ok_and(|output| output.status.success());
    if !WebApis::node_available() || !go {
        eprintln!("skipping: node or go is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Go, "go", WebApis::GO_SERVICE).await;
    let driver = format!("{}{}", WebApis::FILE_FETCH, WebApis::SERVICE_DRIVER);
    let report = WebApis::run(root.path(), &driver);
    WebApis::assert_stamp(&report);
}

#[tokio::test]
async fn a_csharp_web_service_reads_the_clock_and_secure_random_from_the_page() {
    let workload = Command::new("dotnet")
        .args(["workload", "list"])
        .output()
        .is_ok_and(|output| String::from_utf8_lossy(&output.stdout).contains("wasm-tools"));
    if !WebApis::node_available() || !workload {
        eprintln!("skipping: node or the .NET wasm-tools workload is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = ("cs", WebApis::CSHARP_SERVICE);
    let profile = crate::BuildProfile::Development;
    WebApis::publish_with(root.path(), WebLanguage::CSharp, source, profile).await;
    let report = WebApis::run(root.path(), WebApis::SERVICE_DRIVER);
    WebApis::assert_stamp(&report);
}

#[tokio::test]
async fn a_dart_service_reads_the_clock_and_secure_random_from_the_page() {
    if !WebApis::node_available() || !WebApis::dart_available() {
        eprintln!("skipping: node or dart is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish_dart(root.path(), WebApis::DART_SERVICE).await;
    let driver = format!("{}{}", WebApis::FILE_FETCH, WebApis::SERVICE_DRIVER);
    let report = WebApis::run(root.path(), &driver);
    WebApis::assert_stamp(&report);
}

#[tokio::test]
async fn a_dart_service_reads_and_hears_connectivity_visibility_and_preferences() {
    if !WebApis::node_available() || !WebApis::dart_available() {
        eprintln!("skipping: node or dart is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish_dart(root.path(), WebApis::DART_LISTENER).await;
    WebApis::assert_heard(root.path(), true);
}

#[tokio::test]
async fn a_dart_web_service_calls_only_granted_window_controls() {
    if !WebApis::node_available() || !WebApis::dart_available() {
        eprintln!("skipping: node or dart is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish_dart(root.path(), WebApis::DART_WINDOW).await;
    WebApis::assert_window_calls(root.path());
}

#[tokio::test]
async fn a_ruby_web_service_reads_the_clock_and_secure_random_from_the_page() {
    let unavailable = crate::tac_ruby::RubyRuntimeBuild::unavailable_reason();
    if !WebApis::node_available() || unavailable.is_some() {
        eprintln!("skipping: node or the Ruby runtime is unavailable: {unavailable:?}");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Ruby, "rb", WebApis::RUBY_SERVICE).await;
    let driver = format!("{}{}", WebApis::FILE_FETCH, WebApis::SERVICE_DRIVER);
    let report = WebApis::run(root.path(), &driver);
    WebApis::assert_stamp(&report);
}

#[tokio::test]
async fn a_rust_web_service_reads_the_clock_and_secure_random_from_the_page() {
    if !WebApis::node_available() || !WebApis::rust_web_target() {
        eprintln!("skipping: node or the wasm32 Rust target is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Rust, "rs", WebApis::RUST_SERVICE).await;
    let report = WebApis::run(root.path(), WebApis::SERVICE_DRIVER);
    WebApis::assert_stamp(&report);
}

#[tokio::test]
async fn a_rust_web_service_reads_and_hears_connectivity_visibility_and_preferences() {
    if !WebApis::node_available() || !WebApis::rust_web_target() {
        eprintln!("skipping: node or the wasm32 Rust target is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Rust, "rs", WebApis::RUST_LISTENER).await;
    WebApis::assert_heard(root.path(), false);
}

#[tokio::test]
async fn a_go_web_service_reads_and_hears_connectivity_visibility_and_preferences() {
    let go = Command::new("go")
        .arg("version")
        .output()
        .is_ok_and(|output| output.status.success());
    if !WebApis::node_available() || !go {
        eprintln!("skipping: node or go is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Go, "go", WebApis::GO_LISTENER).await;
    WebApis::assert_heard(root.path(), true);
}

#[tokio::test]
async fn a_csharp_web_service_reads_and_hears_connectivity_visibility_and_preferences() {
    let workload = Command::new("dotnet")
        .args(["workload", "list"])
        .output()
        .is_ok_and(|output| String::from_utf8_lossy(&output.stdout).contains("wasm-tools"));
    if !WebApis::node_available() || !workload {
        eprintln!("skipping: node or the .NET wasm-tools workload is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = ("cs", WebApis::CSHARP_LISTENER);
    let profile = crate::BuildProfile::Development;
    WebApis::publish_with(root.path(), WebLanguage::CSharp, source, profile).await;
    WebApis::assert_heard(root.path(), false);
}

#[tokio::test]
async fn a_ruby_web_service_reads_and_hears_connectivity_visibility_and_preferences() {
    let unavailable = crate::tac_ruby::RubyRuntimeBuild::unavailable_reason();
    if !WebApis::node_available() || unavailable.is_some() {
        eprintln!("skipping: node or the Ruby runtime is unavailable: {unavailable:?}");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Ruby, "rb", WebApis::RUBY_LISTENER).await;
    WebApis::assert_heard(root.path(), true);
}

#[tokio::test]
async fn a_rust_web_service_hears_the_answers_to_its_own_browser_calls() {
    if !WebApis::node_available() || !WebApis::rust_web_target() {
        eprintln!("skipping: node or the wasm32 Rust target is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Rust, "rs", WebApis::RUST_PROMPTS).await;
    WebApis::assert_answered(root.path(), false);
}

#[tokio::test]
async fn a_go_web_service_hears_the_answers_to_its_own_browser_calls() {
    let go = Command::new("go")
        .arg("version")
        .output()
        .is_ok_and(|output| output.status.success());
    if !WebApis::node_available() || !go {
        eprintln!("skipping: node or go is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Go, "go", WebApis::GO_PROMPTS).await;
    WebApis::assert_answered(root.path(), true);
}

#[tokio::test]
async fn a_csharp_web_service_hears_the_answers_to_its_own_browser_calls() {
    let workload = Command::new("dotnet")
        .args(["workload", "list"])
        .output()
        .is_ok_and(|output| String::from_utf8_lossy(&output.stdout).contains("wasm-tools"));
    if !WebApis::node_available() || !workload {
        eprintln!("skipping: node or the .NET wasm-tools workload is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = ("cs", WebApis::CSHARP_PROMPTS);
    let profile = crate::BuildProfile::Development;
    WebApis::publish_with(root.path(), WebLanguage::CSharp, source, profile).await;
    WebApis::assert_answered(root.path(), false);
}

#[tokio::test]
async fn a_csharp_web_service_calls_only_granted_window_controls() {
    let workload = Command::new("dotnet")
        .args(["workload", "list"])
        .output()
        .is_ok_and(|output| String::from_utf8_lossy(&output.stdout).contains("wasm-tools"));
    if !WebApis::node_available() || !workload {
        assert!(
            std::env::var_os("CI").is_none(),
            "CI must provide node and the .NET wasm-tools workload"
        );
        eprintln!("skipping: node or the .NET wasm-tools workload is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = ("cs", WebApis::CSHARP_WINDOW);
    let profile = crate::BuildProfile::Development;
    WebApis::publish_with(root.path(), WebLanguage::CSharp, source, profile).await;
    let report = WebApis::run(root.path(), WebApis::WINDOW_SERVICE_DRIVER);
    assert_eq!(
        report["tab"],
        serde_json::json!({
            "granted": false,
            "minimize": "The minimize window control needs the native app window.",
        }),
        "{report}"
    );
    assert_eq!(
        report["app"],
        serde_json::json!({
            "granted": true,
            "closeGranted": false,
            "minimize": "sent",
            "close": "The close window control is not granted. Add \"close\" to tac.application.window.controls in client/manifest.json.",
            "title": "sent",
        }),
        "{report}"
    );
    assert_eq!(
        report["sent"],
        serde_json::json!([
            ["window.minimize", {}],
            ["window.title", {"title": "Report"}],
        ]),
        "{report}"
    );
}

#[tokio::test]
async fn a_dart_service_hears_the_answers_to_its_own_browser_calls() {
    if !WebApis::node_available() || !WebApis::dart_available() {
        eprintln!("skipping: node or dart is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish_dart(root.path(), WebApis::DART_PROMPTS).await;
    WebApis::assert_answered(root.path(), true);
}

#[tokio::test]
async fn a_ruby_web_service_hears_the_answers_to_its_own_browser_calls() {
    let unavailable = crate::tac_ruby::RubyRuntimeBuild::unavailable_reason();
    if !WebApis::node_available() || unavailable.is_some() {
        eprintln!("skipping: node or the Ruby runtime is unavailable: {unavailable:?}");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Ruby, "rb", WebApis::RUBY_PROMPTS).await;
    WebApis::assert_answered(root.path(), true);
}

fn lua_unavailable() -> bool {
    let unavailable = crate::tac_lua::LuaRuntimeBuild::unavailable_reason();
    let missing = [!WebApis::node_available(), unavailable.is_some()].contains(&true);
    if missing {
        eprintln!("skipping: node or the Lua runtime is unavailable: {unavailable:?}");
    }
    missing
}

#[tokio::test]
async fn a_lua_web_service_reads_the_clock_and_secure_random_from_the_page() {
    if lua_unavailable() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Lua, "lua", WebApis::LUA_SERVICE).await;
    let driver = format!("{}{}", WebApis::FILE_FETCH, WebApis::SERVICE_DRIVER);
    let report = WebApis::run(root.path(), &driver);
    WebApis::assert_stamp(&report);
}

#[tokio::test]
async fn a_lua_web_service_reads_and_hears_connectivity_visibility_and_preferences() {
    if lua_unavailable() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Lua, "lua", WebApis::LUA_LISTENER).await;
    WebApis::assert_heard(root.path(), true);
}

#[tokio::test]
async fn a_lua_web_service_hears_the_answers_to_its_own_browser_calls() {
    if lua_unavailable() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Lua, "lua", WebApis::LUA_PROMPTS).await;
    WebApis::assert_answered(root.path(), true);
}

async fn publish_swift(root: &Path, source: &str) -> bool {
    if !super::swift_tests::swift_web_ready() {
        eprintln!("skipping: the Swift SDK for WebAssembly, swiftc or node is unavailable");
        return false;
    }
    let source = ("swift", source);
    let profile = crate::BuildProfile::Development;
    WebApis::publish_with(root, WebLanguage::Swift, source, profile).await;
    true
}

#[tokio::test]
async fn a_swift_web_service_reads_the_clock_and_secure_random_from_the_page() {
    let root = tempfile::tempdir().expect("project");
    if !publish_swift(root.path(), WebApis::SWIFT_SERVICE).await {
        return;
    }
    let driver = format!("{}{}", WebApis::FILE_FETCH, WebApis::SERVICE_DRIVER);
    let report = WebApis::run(root.path(), &driver);
    WebApis::assert_stamp(&report);
}

#[tokio::test]
async fn a_swift_web_service_reads_and_hears_connectivity_visibility_and_preferences() {
    let root = tempfile::tempdir().expect("project");
    if !publish_swift(root.path(), WebApis::SWIFT_LISTENER).await {
        return;
    }
    WebApis::assert_heard(root.path(), true);
}

#[tokio::test]
async fn a_swift_web_service_hears_the_answers_to_its_own_browser_calls() {
    let root = tempfile::tempdir().expect("project");
    if !publish_swift(root.path(), WebApis::SWIFT_PROMPTS).await {
        return;
    }
    WebApis::assert_answered(root.path(), true);
}

async fn publish_java(root: &Path, source: &str) -> bool {
    if !super::java_tests::java_web_ready() {
        eprintln!("skipping: TeaVM (TAC_TEAVM_HOME), javac or node is unavailable");
        return false;
    }
    let source = ("java", source);
    let profile = crate::BuildProfile::Development;
    WebApis::publish_with(root, WebLanguage::Java, source, profile).await;
    true
}

#[tokio::test]
async fn a_java_web_service_reads_the_clock_and_secure_random_from_the_page() {
    let root = tempfile::tempdir().expect("project");
    if !publish_java(root.path(), WebApis::JAVA_SERVICE).await {
        return;
    }
    let driver = format!("{}{}", WebApis::FILE_FETCH, WebApis::SERVICE_DRIVER);
    let report = WebApis::run(root.path(), &driver);
    WebApis::assert_stamp(&report);
}

#[tokio::test]
async fn a_java_web_service_reads_and_hears_connectivity_visibility_and_preferences() {
    let root = tempfile::tempdir().expect("project");
    if !publish_java(root.path(), WebApis::JAVA_LISTENER).await {
        return;
    }
    WebApis::assert_heard(root.path(), true);
}

#[tokio::test]
async fn a_java_web_service_hears_the_answers_to_its_own_browser_calls() {
    let root = tempfile::tempdir().expect("project");
    if !publish_java(root.path(), WebApis::JAVA_PROMPTS).await {
        return;
    }
    let driver = WebApis::PROMPTS_DRIVER.replace("stamp.notify()", "stamp.notifyPage()");
    WebApis::assert_answered_by(root.path(), true, &driver);
}

#[tokio::test]
async fn a_java_web_service_calls_only_granted_window_controls() {
    let root = tempfile::tempdir().expect("project");
    if !publish_java(root.path(), WebApis::JAVA_WINDOW).await {
        return;
    }
    WebApis::assert_window_calls(root.path());
}

#[tokio::test]
async fn a_cpp_web_service_reads_the_clock_and_secure_random_from_the_page() {
    if !WebApis::node_available() || !WebApis::cpp_available() {
        eprintln!("skipping: node or em++ is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Cpp, "hpp", WebApis::CPP_SERVICE).await;
    let driver = format!("{}{}", WebApis::FILE_FETCH, WebApis::SERVICE_DRIVER);
    let report = WebApis::run(root.path(), &driver);
    WebApis::assert_stamp(&report);
}

#[tokio::test]
async fn a_cpp_web_service_reads_and_hears_connectivity_visibility_and_preferences() {
    if !WebApis::node_available() || !WebApis::cpp_available() {
        eprintln!("skipping: node or em++ is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Cpp, "hpp", WebApis::CPP_LISTENER).await;
    WebApis::assert_heard(root.path(), true);
}

#[tokio::test]
async fn a_cpp_web_service_hears_the_answers_to_its_own_browser_calls() {
    if !WebApis::node_available() || !WebApis::cpp_available() {
        eprintln!("skipping: node or em++ is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Cpp, "hpp", WebApis::CPP_PROMPTS).await;
    WebApis::assert_answered(root.path(), true);
}

#[tokio::test]
async fn a_cpp_web_service_reads_the_standard_clock_and_random_device() {
    if !WebApis::node_available() || !WebApis::cpp_available() {
        eprintln!("skipping: node or em++ is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Cpp, "hpp", WebApis::CPP_STANDARD).await;
    let driver = format!("{}{}", WebApis::FILE_FETCH, WebApis::STANDARD_DRIVER);
    let report = WebApis::run(root.path(), &driver);
    assert_eq!(report, serde_json::json!({"seeded": true, "ticking": true}));
}

impl WebApis {
    const PUSH_KEY: &str =
        "BEl62iUYgUivxIkv69yViEuiBIa-Ib9-SkvMeAtA3LFgDzkrxZJjSgSnfckjBJuBkr3qBUYIHBQFLXYp5Nksh8U";

    const PUSH_DRIVER: &str = r#";(0, eval)(`${await readFile('./tac-web.js', 'utf8')}\nglobalThis.TacWebApis = TacWebApis`)
const { default: TacApplicationEvents } = await import('./application-events.mjs')
const { default: StampService, __tachyon_event_plan__: plan } = await import('./StampService.js')
__GRANT_STUBS__
grants.content = 'push'
const asked = []
const subscribed = { endpoint: 'https://push.example.com/send/1', p256dh: 'BPublic', auth: 'secret', expirationTime: 0 }
globalThis[Symbol.for('tachyon.tac.push')] = {
  supported: () => true,
  subscribe: (key) => { asked.push(key); return async () => ['PushSubscribed', subscribed] },
  subscription: () => async () => ['PushUnsubscribed', { endpoint: '' }],
  unsubscribe: () => async () => ['PushUnsubscribed', { endpoint: '' }],
}
const bus = new TacApplicationEvents({ changed: () => {}, failed: () => { throw new Error('Event delivery failed') } })
TacWebApis.events = { publish: (name, value) => bus.publish(name, value), send: (owner, name, value) => bus.send(owner, name, value) }
const stamp = new StampService({})
bus.attach(stamp, plan.types[0], { applicationEventPublisher: null })
await bus.initialize(stamp)
const supported = stamp.available()
stamp.subscribe()
await new Promise((resolve) => setTimeout(resolve, 0))
globalThis[Symbol.for('tachyon.tac.web')].pageEvent(['PushReceived', { tag: 'mail-7', path: '/mail/7', data: '{"thread":7}' }])
await new Promise((resolve) => setTimeout(resolve, 0))
console.log(JSON.stringify({ supported, endpoint: stamp.endpoint, received: stamp.received, asked }))
process.exit(0)
"#;

    const RUST_PUSH: &str = r#"#[Service]
#[derive(Default)]
struct StampService {
    push: Push,
    endpoint: String,
    received: String,
}

impl StampService {
    pub fn available(&self) -> bool {
        self.push.supported().unwrap_or(false)
    }

    pub fn subscribe(&self) {
        let _ = self.push.subscribe("__KEY__");
    }

    #[OnEvent]
    pub fn hear_subscribed(&mut self, subscribed: PushSubscribed) {
        self.endpoint = subscribed.endpoint;
    }

    #[OnEvent]
    pub fn hear_received(&mut self, received: PushReceived) {
        self.received = format!("{} {} {}", received.tag, received.path, received.data);
    }
}
"#;

    const GO_PUSH: &str = r#"// @Service
type StampService struct {
	// @Needs
	push     Push
	Endpoint string
	Received string
}

func (stamp *StampService) Available() bool {
	supported, _ := stamp.push.Supported()
	return supported
}

func (stamp *StampService) Subscribe() {
	_ = stamp.push.Subscribe("__KEY__")
}

// @OnEvent
func (stamp *StampService) HearSubscribed(subscribed PushSubscribed) {
	stamp.Endpoint = subscribed.Endpoint
}

// @OnEvent
func (stamp *StampService) HearReceived(received PushReceived) {
	stamp.Received = received.Tag + " " + received.Path + " " + received.Data
}
"#;

    const CSHARP_PUSH: &str = r#"[Service]
public class StampService
{
    private readonly Push push = new();
    public string Endpoint = "";
    public string Received = "";

    public bool Available() => push.Supported();

    public void Subscribe() => push.Subscribe("__KEY__");

    [OnEvent]
    public void HearSubscribed(PushSubscribed subscribed)
    {
        Endpoint = subscribed.Endpoint;
    }

    [OnEvent]
    public void HearReceived(PushReceived received)
    {
        Received = received.Tag + " " + received.Path + " " + received.Data;
    }
}
"#;

    const FSHARP_PUSH: &str = r#"[<Service>]
type StampService() =
    let push = Push()
    member val Endpoint: string = "" with get, set
    member val Received: string = "" with get, set
    member this.Available() : bool = push.Supported()
    member this.Subscribe() : unit = push.Subscribe("__KEY__")
    [<OnEvent>]
    member this.HearSubscribed(subscribed: PushSubscribed) : unit = this.Endpoint <- subscribed.Endpoint
    [<OnEvent>]
    member this.HearReceived(received: PushReceived) : unit = this.Received <- received.Tag + " " + received.Path + " " + received.Data
"#;

    const SWIFT_PUSH: &str = r#"@Service
final class StampService {
    private let push = Push()
    var endpoint: String = ""
    var received: String = ""

    func available() -> Bool {
        (try? push.supported()) ?? false
    }

    func subscribe() throws {
        try push.subscribe(applicationServerKey: "__KEY__")
    }

    @OnEvent
    func hearSubscribed(_ subscribed: PushSubscribed) {
        endpoint = subscribed.endpoint
    }

    @OnEvent
    func hearReceived(_ received: PushReceived) {
        self.received = "\(received.tag) \(received.path) \(received.data)"
    }
}
"#;

    const KOTLIN_PUSH: &str = r#"@Service
class StampService {
    private val push = Push()
    var endpoint: String = ""
    var received: String = ""

    fun available(): Boolean = push.supported()

    fun subscribe() {
        push.subscribe("__KEY__")
    }

    @OnEvent
    fun hearSubscribed(subscribed: PushSubscribed) {
        endpoint = subscribed.endpoint
    }

    @OnEvent
    fun hearReceived(pushed: PushReceived) {
        received = pushed.tag + " " + pushed.path + " " + pushed.data
    }
}
"#;

    const JAVA_PUSH: &str = r#"@Service
class StampService {
    private final Push push = new Push();
    String endpoint = "";
    String received = "";

    boolean available() {
        return push.supported();
    }

    void subscribe() {
        push.subscribe("__KEY__");
    }

    @OnEvent
    void hearSubscribed(PushSubscribed subscribed) {
        endpoint = subscribed.endpoint();
    }

    @OnEvent
    void hearReceived(PushReceived pushed) {
        received = pushed.tag() + " " + pushed.path() + " " + pushed.data();
    }
}
"#;

    const DART_PUSH: &str = r"@Service()
class StampService {
  @Needs()
  final Push push;
  String endpoint = '';
  String received = '';

  bool available() => push.supported();

  void subscribe() => push.subscribe('__KEY__');

  @OnEvent
  void hearSubscribed(PushSubscribed subscribed) {
    endpoint = subscribed.endpoint;
  }

  @OnEvent
  void hearReceived(PushReceived pushed) {
    received = '${pushed.tag} ${pushed.path} ${pushed.data}';
  }
}
";

    const RUBY_PUSH: &str = r#"#[Service]
class StampService
  attr_accessor :endpoint, :received

  def initialize
    @endpoint = ""
    @received = ""
  end

  def available
    Push.new.supported
  end

  def subscribe
    Push.new.subscribe("__KEY__")
  end

  # @param subscribed [PushSubscribed]
  #[OnEvent]
  def hear_subscribed(subscribed)
    @endpoint = subscribed.endpoint
  end

  # @param pushed [PushReceived]
  #[OnEvent]
  def hear_received(pushed)
    @received = [pushed.tag, pushed.path, pushed.data].join(" ")
  end
end
"#;

    const LUA_PUSH: &str = "-- @Service\n---@class StampService\nStampService = {\n  ---@type string\n  endpoint = \"\",\n  ---@type string\n  received = \"\",\n}\n\n\
         ---@return boolean\nfunction StampService:available()\n  return Push:supported()\nend\n\n\
         ---@return nil\nfunction StampService:subscribe()\n  Push:subscribe(\"__KEY__\")\nend\n\n\
         ---@param subscribed PushSubscribed\n---@return nil\n-- @OnEvent\nfunction StampService:hear_subscribed(subscribed)\n  self.endpoint = subscribed.endpoint\nend\n\n\
         ---@param pushed PushReceived\n---@return nil\n-- @OnEvent\nfunction StampService:hear_received(pushed)\n  self.received = pushed.tag .. \" \" .. pushed.path .. \" \" .. pushed.data\nend\n";

    const CPP_PUSH: &str = r#"#pragma once
#include <string>

class [[Service]] StampService {
public:
    [[Needs]] Push& push;
    std::string endpoint;
    std::string received;

    bool available() { return push.supported(); }

    void subscribe() { push.subscribe("__KEY__"); }

    [[OnEvent]] void hearSubscribed(const PushSubscribed& subscribed) { endpoint = subscribed.endpoint; }

    [[OnEvent]] void hearReceived(const PushReceived& pushed) { received = pushed.tag + " " + pushed.path + " " + pushed.data; }
};
"#;

    fn push_source(template: &str) -> String {
        template.replace("__KEY__", Self::PUSH_KEY)
    }

    fn assert_pushed(root: &Path, fetches_files: bool) {
        Self::write(
            root,
            "application-events.mjs",
            Self::EVENTS_RUNTIME.as_bytes(),
        );
        let pushed = Self::PUSH_DRIVER.replace("__GRANT_STUBS__", Self::GRANT_STUBS);
        let driver = if fetches_files {
            format!("{}{pushed}", Self::FILE_FETCH)
        } else {
            pushed
        };
        let report = Self::run(root, &driver);
        assert_eq!(
            report,
            serde_json::json!({
                "supported": true,
                "endpoint": "https://push.example.com/send/1",
                "received": "mail-7 /mail/7 {\"thread\":7}",
                "asked": [Self::PUSH_KEY],
            })
        );
    }
}

#[tokio::test]
async fn a_rust_web_service_subscribes_to_web_push() {
    if !WebApis::node_available() || !WebApis::rust_web_target() {
        eprintln!("skipping: node or the wasm32 Rust target is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = WebApis::push_source(WebApis::RUST_PUSH);
    WebApis::publish(root.path(), WebLanguage::Rust, "rs", &source).await;
    WebApis::assert_pushed(root.path(), false);
}

#[tokio::test]
async fn a_go_web_service_subscribes_to_web_push() {
    let go = Command::new("go")
        .arg("version")
        .output()
        .is_ok_and(|output| output.status.success());
    if !WebApis::node_available() || !go {
        eprintln!("skipping: node or go is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = WebApis::push_source(WebApis::GO_PUSH);
    WebApis::publish(root.path(), WebLanguage::Go, "go", &source).await;
    WebApis::assert_pushed(root.path(), true);
}

fn dotnet_wasm_ready() -> bool {
    let workload = Command::new("dotnet")
        .args(["workload", "list"])
        .output()
        .is_ok_and(|output| String::from_utf8_lossy(&output.stdout).contains("wasm-tools"));
    WebApis::node_available() && workload
}

#[tokio::test]
async fn a_csharp_web_service_subscribes_to_web_push() {
    if !dotnet_wasm_ready() {
        eprintln!("skipping: node or the .NET wasm-tools workload is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = WebApis::push_source(WebApis::CSHARP_PUSH);
    let profile = crate::BuildProfile::Development;
    WebApis::publish_with(root.path(), WebLanguage::CSharp, ("cs", &source), profile).await;
    WebApis::assert_pushed(root.path(), false);
}

#[tokio::test]
async fn an_fsharp_web_service_subscribes_to_web_push() {
    if !dotnet_wasm_ready() {
        eprintln!("skipping: node or the .NET wasm-tools workload is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = WebApis::push_source(WebApis::FSHARP_PUSH);
    let profile = crate::BuildProfile::Development;
    WebApis::publish_with(root.path(), WebLanguage::CSharp, ("fs", &source), profile).await;
    WebApis::assert_pushed(root.path(), false);
}

#[tokio::test]
async fn a_dart_service_subscribes_to_web_push() {
    if !WebApis::node_available() || !WebApis::dart_available() {
        eprintln!("skipping: node or dart is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish_dart(root.path(), &WebApis::push_source(WebApis::DART_PUSH)).await;
    WebApis::assert_pushed(root.path(), true);
}

#[tokio::test]
async fn a_ruby_web_service_subscribes_to_web_push() {
    let unavailable = crate::tac_ruby::RubyRuntimeBuild::unavailable_reason();
    if !WebApis::node_available() || unavailable.is_some() {
        eprintln!("skipping: node or the Ruby runtime is unavailable: {unavailable:?}");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = WebApis::push_source(WebApis::RUBY_PUSH);
    WebApis::publish(root.path(), WebLanguage::Ruby, "rb", &source).await;
    WebApis::assert_pushed(root.path(), true);
}

#[tokio::test]
async fn a_lua_web_service_subscribes_to_web_push() {
    if lua_unavailable() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = WebApis::push_source(WebApis::LUA_PUSH);
    WebApis::publish(root.path(), WebLanguage::Lua, "lua", &source).await;
    WebApis::assert_pushed(root.path(), true);
}

#[tokio::test]
async fn a_swift_web_service_subscribes_to_web_push() {
    let root = tempfile::tempdir().expect("project");
    if !publish_swift(root.path(), &WebApis::push_source(WebApis::SWIFT_PUSH)).await {
        return;
    }
    WebApis::assert_pushed(root.path(), true);
}

#[tokio::test]
async fn a_kotlin_web_service_subscribes_to_web_push() {
    if !super::kotlin_tests::kotlin_web_ready() {
        eprintln!("skipping: kotlinc-js, the Kotlin wasm stdlib or node is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = WebApis::push_source(WebApis::KOTLIN_PUSH);
    WebApis::publish(root.path(), WebLanguage::Kotlin, "kt", &source).await;
    WebApis::assert_pushed(root.path(), true);
}

#[tokio::test]
async fn a_java_web_service_subscribes_to_web_push() {
    let root = tempfile::tempdir().expect("project");
    if !publish_java(root.path(), &WebApis::push_source(WebApis::JAVA_PUSH)).await {
        return;
    }
    WebApis::assert_pushed(root.path(), true);
}

#[tokio::test]
async fn a_cpp_web_service_subscribes_to_web_push() {
    if !WebApis::node_available() || !WebApis::cpp_available() {
        eprintln!("skipping: node or em++ is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = WebApis::push_source(WebApis::CPP_PUSH);
    WebApis::publish(root.path(), WebLanguage::Cpp, "hpp", &source).await;
    WebApis::assert_pushed(root.path(), true);
}

#[tokio::test]
async fn a_rust_web_service_picks_reads_and_uploads_files() {
    if !WebApis::node_available() || !WebApis::rust_web_target() {
        eprintln!("skipping: node or the wasm32 Rust target is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Rust, "rs", WebApis::RUST_FILES).await;
    WebApis::assert_files_answered(root.path(), false);
}

#[tokio::test]
async fn a_go_web_service_picks_reads_and_uploads_files() {
    let go = Command::new("go")
        .arg("version")
        .output()
        .is_ok_and(|output| output.status.success());
    if !WebApis::node_available() || !go {
        eprintln!("skipping: node or go is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Go, "go", WebApis::GO_FILES).await;
    WebApis::assert_files_answered(root.path(), true);
}

#[tokio::test]
async fn a_csharp_web_service_picks_reads_and_uploads_files() {
    if !dotnet_wasm_ready() {
        eprintln!("skipping: node or the .NET wasm-tools workload is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    let source = ("cs", WebApis::CSHARP_FILES);
    let profile = crate::BuildProfile::Development;
    WebApis::publish_with(root.path(), WebLanguage::CSharp, source, profile).await;
    WebApis::assert_files_answered(root.path(), false);
}

#[tokio::test]
async fn a_dart_service_picks_reads_and_uploads_files() {
    if !WebApis::node_available() || !WebApis::dart_available() {
        eprintln!("skipping: node or dart is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish_dart(root.path(), WebApis::DART_FILES).await;
    WebApis::assert_files_answered(root.path(), true);
}

#[tokio::test]
async fn a_ruby_web_service_picks_reads_and_uploads_files() {
    let unavailable = crate::tac_ruby::RubyRuntimeBuild::unavailable_reason();
    if !WebApis::node_available() || unavailable.is_some() {
        eprintln!("skipping: node or the Ruby runtime is unavailable: {unavailable:?}");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Ruby, "rb", WebApis::RUBY_FILES).await;
    WebApis::assert_files_answered(root.path(), true);
}

#[tokio::test]
async fn a_lua_web_service_picks_reads_and_uploads_files() {
    if lua_unavailable() {
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Lua, "lua", WebApis::LUA_FILES).await;
    WebApis::assert_files_answered(root.path(), true);
}

#[tokio::test]
async fn a_swift_web_service_picks_reads_and_uploads_files() {
    let root = tempfile::tempdir().expect("project");
    if !publish_swift(root.path(), WebApis::SWIFT_FILES).await {
        return;
    }
    WebApis::assert_files_answered(root.path(), true);
}

#[tokio::test]
async fn a_java_web_service_picks_reads_and_uploads_files() {
    let root = tempfile::tempdir().expect("project");
    if !publish_java(root.path(), WebApis::JAVA_FILES).await {
        return;
    }
    WebApis::assert_files_answered(root.path(), true);
}

#[tokio::test]
async fn a_cpp_web_service_picks_reads_and_uploads_files() {
    if !WebApis::node_available() || !WebApis::cpp_available() {
        eprintln!("skipping: node or em++ is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("project");
    WebApis::publish(root.path(), WebLanguage::Cpp, "hpp", WebApis::CPP_FILES).await;
    WebApis::assert_files_answered(root.path(), true);
}

#[path = "storage_space_tests.rs"]
mod storage_space_tests;

#[path = "passkeys_tests.rs"]
mod passkeys_tests;

#[path = "peers_tests.rs"]
mod peers_tests;

#[path = "recorder_tests.rs"]
mod recorder_tests;

#[path = "blobs_tests.rs"]
mod blobs_tests;
#[path = "code_scanner_tests.rs"]
mod code_scanner_tests;
#[path = "crypto_tests.rs"]
mod crypto_tests;
#[path = "media_tests.rs"]
mod media_tests;

#[path = "locks_tests.rs"]
mod locks_tests;

#[path = "locks_go_tests.rs"]
mod locks_go_tests;

#[path = "locks_swift_tests.rs"]
mod locks_swift_tests;

#[path = "locks_kotlin_tests.rs"]
mod locks_kotlin_tests;

#[path = "locks_java_tests.rs"]
mod locks_java_tests;

#[path = "locks_csharp_tests.rs"]
mod locks_csharp_tests;

#[path = "locks_dart_tests.rs"]
mod locks_dart_tests;

#[path = "locks_ruby_tests.rs"]
mod locks_ruby_tests;

#[path = "locks_lua_tests.rs"]
mod locks_lua_tests;

#[path = "locks_cpp_tests.rs"]
mod locks_cpp_tests;

#[test]
fn a_service_that_needs_a_module_api_calls_it_through_its_injected_copy() {
    const NEEDS_DRIVER: &str = r#"const reached = []
globalThis.document = { visibilityState: 'visible', addEventListener: () => {}, querySelector: (selector) => selector === 'meta[name="tachyon-browser-apis"]' ? { content: 'peers microphone' } : null }
Object.defineProperty(globalThis, 'navigator', { configurable: true, value: { onLine: true, language: 'en', userActivation: { isActive: true } } })
const fake = (api, calls) => Object.freeze({ supported: () => true, calls: Object.freeze(calls), ...Object.fromEntries(calls.map((call) => [call, (reply, ...values) => { reached.push([api, call, ...values]); return null }])) })
globalThis[Symbol.for('tachyon.tac.peers')] = fake('peers', ['open', 'close'])
globalThis[Symbol.for('tachyon.tac.media')] = fake('media', ['devices', 'captureMicrophone'])
const Web = (0, eval)((await readFile('./tac-web.js', 'utf8')) + '\nTacWebApis')
const Events = (0, eval)((await readFile('./application-events.js', 'utf8')) + '\nTacApplicationEvents')
const events = new Events({ changed: () => {}, failed: () => {} })
const service = {}
events.attach(service, { resources: [{ field: 'peers', name: 'peers' }, { field: 'media', name: 'media' }] }, { peers: Web.apis.peers, media: Web.apis.media })
const report = {}
report.keys = [Object.keys(service.peers), Object.keys(service.media)]
report.calls = [typeof service.peers.open, typeof service.media.devices]
try { service.peers.open('room'); service.media.devices('r1') } catch (error) { report.error = error.message }
report.reached = reached
console.log(JSON.stringify(report))
"#;
    if !WebApis::node_available() {
        eprintln!("skipping: node is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("root");
    WebApis::write(
        root.path(),
        "application-events.js",
        include_str!("../template/application-events.js").as_bytes(),
    );
    let report = WebApis::run(root.path(), NEEDS_DRIVER);
    assert_eq!(
        report["keys"],
        serde_json::json!([
            ["supported", "open", "close"],
            ["supported", "devices", "captureMicrophone"]
        ]),
        "{report}"
    );
    assert_eq!(report["calls"], serde_json::json!(["function", "function"]));
    assert_eq!(
        report["reached"],
        serde_json::json!([["peers", "open", "room"], ["media", "devices", "r1"]]),
        "a service field from @Needs reaches the module's own call"
    );
}

#[test]
fn a_module_api_forwards_only_the_calls_its_module_lists() {
    const MODULE_DRIVER: &str = r#"const reached = []
const grants = { content: 'microphone' }
globalThis.document = { visibilityState: 'visible', addEventListener: () => {}, querySelector: (selector) => selector === 'meta[name="tachyon-browser-apis"]' ? grants : null }
const activation = { isActive: false }
Object.defineProperty(globalThis, 'navigator', { configurable: true, value: { onLine: true, language: 'en', userActivation: activation } })
globalThis[Symbol.for('tachyon.tac.media')] = Object.freeze({
  supported: (feature) => feature === 'capture',
  grant: () => 'microphone',
  calls: Object.freeze(['devices', 'captureScreen']),
  devices: (reply, request) => { reached.push(['devices', request]); return null },
  captureScreen: (reply, track) => { reached.push(['captureScreen', track]); return null },
  strat: () => { reached.push(['strat']); return null },
})
;(0, eval)(await readFile('./tac-web.js', 'utf8'))
const web = globalThis[Symbol.for('tachyon.tac.web')]
const ask = (api, call, args) => JSON.parse(web.host(JSON.stringify({ api, call, args })))
const attempt = (work) => { try { work(); return 'ok' } catch (error) { return error.message } }
const report = {}
report.unknown = ask('media', 'strat').error
report.unknownDirect = attempt(() => web.media.strat())
report.prototype = ['constructor', '__proto__', 'toString', 'valueOf', 'hasOwnProperty', 'then'].map((call) => ask('media', call).error)
report.direct = [typeof web.media.then, typeof web.media[Symbol.iterator], typeof web.media[Symbol.toPrimitive], String(web.media), web.media.constructor === Object]
report.awaited = await Promise.race([Promise.resolve(web.media).then((value) => value === web.media), new Promise((resolve) => setTimeout(() => resolve('hung'), 1000))])
report.real = ask('media', 'devices', ['r1'])
report.supported = [ask('media', 'supported', ['capture']).value, ask('media', 'supported', ['nothing']).value]
report.noGesture = ask('media', 'captureScreen', ['screen']).error
activation.isActive = true
report.gesture = ask('media', 'captureScreen', ['screen'])
grants.content = ''
report.notGranted = ask('media', 'devices', ['r2']).error
report.reached = reached
report.keys = Object.keys(web.media)
const copy = Object.fromEntries(Object.keys(web.media).map((call) => [call, (...values) => web.media[call](...values)]))
report.copied = [copy.supported('capture'), typeof copy.captureScreen]
console.log(JSON.stringify(report))
"#;
    if !WebApis::node_available() {
        eprintln!("skipping: node is unavailable");
        return;
    }
    let root = tempfile::tempdir().expect("root");
    let report = WebApis::run(root.path(), MODULE_DRIVER);
    assert_eq!(report["unknown"], "media has no call 'strat'.", "{report}");
    assert_eq!(
        report["keys"],
        serde_json::json!(["supported", "devices", "captureScreen"]),
        "a service copies a module API by its keys, so the forwarder lists the module's calls"
    );
    assert_eq!(report["copied"], serde_json::json!([true, "function"]));
    assert_eq!(report["unknownDirect"], "media has no call 'strat'.");
    let not_a_call = |call: &str| format!("Tachyon has no browser call named 'media.{call}'.");
    assert_eq!(
        report["prototype"],
        serde_json::json!(
            [
                "constructor",
                "__proto__",
                "toString",
                "valueOf",
                "hasOwnProperty",
                "then"
            ]
            .map(not_a_call)
        ),
        "prototype names and then never reach the module"
    );
    assert_eq!(
        report["direct"],
        serde_json::json!([
            "undefined",
            "undefined",
            "undefined",
            "[object Object]",
            true
        ]),
        "the forwarder is not a promise and has no Symbol members"
    );
    assert_eq!(
        report["awaited"], true,
        "await on the forwarder resolves at once"
    );
    assert_eq!(report["real"], serde_json::json!({"value": null}));
    assert_eq!(report["supported"], serde_json::json!([true, false]));
    assert_eq!(
        report["noGesture"],
        "The microphone browser API needs a user action. Call it from a click or key handler."
    );
    assert_eq!(report["gesture"], serde_json::json!({"value": null}));
    assert_eq!(
        report["notGranted"],
        "The microphone browser API is not granted. Add \"microphone\" to tac.browserApis in client/manifest.json."
    );
    assert_eq!(
        report["reached"],
        serde_json::json!([["devices", "r1"], ["captureScreen", "screen"]]),
        "only listed calls reach the module"
    );
}
