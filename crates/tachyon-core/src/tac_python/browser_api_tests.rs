use super::backend_tests::PythonPage;
use super::python_browser_apis::PythonBrowserApis;
use super::python_provider_source::PythonProviderSource;
use crate::route_types::ModelTable;
use serde_json::json;
use std::collections::BTreeSet;
use std::path::Path;
use yckr_core::web_api_clients::WebApiClients;

struct BrowserApiPage;

impl BrowserApiPage {
    const STAMP: [(&'static str, &'static str); 1] = [(
        "client/services/StampService.py",
        "from typing import Annotated\n\n\
         @service\n\
         class StampService:\n\
         \x20   clock: Annotated[Clock, needs]\n\
         \x20   secure_random: Annotated[SecureRandom, needs]\n\
         \x20   connectivity: Annotated[Connectivity, needs]\n\
         \x20   page_visibility: Annotated[PageVisibility, needs]\n\
         \x20   preferences: Annotated[Preferences, needs]\n\
         \x20   clipboard: Annotated[Clipboard, needs]\n\
         \x20   share: Annotated[Share, needs]\n\
         \x20   notifications: Annotated[Notifications, needs]\n\
         \x20   geolocation: Annotated[Geolocation, needs]\n\
         \x20   window_controls: Annotated[WindowControls, needs]\n\
         \x20   focus: Annotated[Focus, needs]\n\
         \x20   place: str = ''\n\n\
         \x20   def times(self) -> str:\n\
         \x20       return f'{self.clock.now_ms()} {self.clock.monotonic_ms()} {self.clock.time_zone()}'\n\n\
         \x20   def random(self) -> str:\n\
         \x20       return f'{list(self.secure_random.bytes(4))} {self.secure_random.uuid()}'\n\n\
         \x20   def status(self) -> str:\n\
         \x20       return f'{self.connectivity.online()} {self.page_visibility.visible()} {self.preferences.scheme()} {self.preferences.motion()} {self.preferences.language()}'\n\n\
         \x20   def consent(self) -> str:\n\
         \x20       self.clipboard.write_text('atlas')\n\
         \x20       self.clipboard.read_text()\n\
         \x20       self.share.open('Atlas', 'A map', 'https://example.com/atlas')\n\
         \x20       self.notifications.request_permission()\n\
         \x20       self.notifications.show('Atlas', 'Ready')\n\
         \x20       self.geolocation.current_position()\n\
         \x20       return self.notifications.permission()\n\n\
         \x20   def window(self) -> bool:\n\
         \x20       self.window_controls.minimize()\n\
         \x20       self.window_controls.maximize()\n\
         \x20       self.window_controls.fullscreen()\n\
         \x20       self.window_controls.close()\n\
         \x20       self.window_controls.resize(800, 600)\n\
         \x20       self.window_controls.set_title('Atlas')\n\
         \x20       return self.window_controls.granted('close')\n\n\
         \x20   def dialog(self) -> None:\n\
         \x20       self.focus.trap('dialog')\n\
         \x20       self.focus.move('name')\n\
         \x20       self.focus.release()\n\n\
         \x20   def refused(self) -> str:\n\
         \x20       try:\n\
         \x20           self.secure_random.bytes(65537)\n\
         \x20       except RuntimeError as error:\n\
         \x20           return str(error)\n\
         \x20       return ''\n\n\
         \x20   @on_event\n\
         \x20   def found(self, found: PositionFound) -> None:\n\
         \x20       self.place = f'{found.latitude},{found.longitude}'\n",
    )];

    const DRIVER: &'static str = "_requests = []\n\
         _answers = {'clock.now': 1000, 'clock.monotonic': 5.5, 'clock.timeZone': 'Europe/Paris',\n\
         \x20   'secureRandom.bytes': [1, 2, 3, 4], 'secureRandom.uuid': 'uuid-1', 'connectivity.online': False,\n\
         \x20   'pageVisibility.visible': True, 'preferences.scheme': 'dark', 'preferences.motion': 'reduce',\n\
         \x20   'preferences.language': 'fr', 'notifications.permission': 'granted', 'windowControls.granted': True}\n\
         def _web(text):\n\
         \x20   request = json.loads(text)\n\
         \x20   _requests.append(request)\n\
         \x20   if request['args'] == [65537]:\n\
         \x20       return json.dumps({'error': 'At most 65536 random bytes.'})\n\
         \x20   return json.dumps({'value': _answers.get(request['api'] + '.' + request['call'])})\n\
         _TacPythonRuntime.connect(_emitted.append, None, web=_web)\n\
         _call = lambda name: _ask('stamp', {'op': 'call', 'name': name, 'args': []})\n\
         _report = {'init': _ask('stamp', {'op': 'init', 'props': {}})}\n\
         _report.update({name: _call(name) for name in ['times', 'random', 'status', 'consent', 'window', 'dialog', 'refused']})\n\
         _report['heard'] = _ask('stamp', {'op': 'event', 'name': 'found', 'value': {'latitude': 1.5, 'longitude': 2.5, 'accuracy': 3.0, 'timestamp': 4.0}})\n\
         _report['place'] = _ask('stamp', {'op': 'get', 'name': 'place'})\n\
         _report['requests'] = [[item['api'], item['call'], item['args']] for item in _requests]\n";

    const ALERTS: [(&'static str, &'static str); 1] = [(
        "client/services/StampService.py",
        "from typing import Annotated\n\n\
         @service\n\
         class StampService:\n\
         \x20   push: Annotated[Push, needs]\n\
         \x20   endpoint: str = ''\n\n\
         \x20   def turn_on(self) -> bool:\n\
         \x20       self.push.subscribe('server-key')\n\
         \x20       self.push.subscription()\n\
         \x20       self.push.unsubscribe()\n\
         \x20       return self.push.supported()\n\n\
         \x20   @on_event\n\
         \x20   def subscribed(self, subscribed: PushSubscribed) -> None:\n\
         \x20       self.endpoint = subscribed.endpoint\n\n\
         \x20   @on_event\n\
         \x20   def received(self, pushed: PushReceived) -> None:\n\
         \x20       self.endpoint = f'{pushed.tag} {pushed.path} {pushed.data}'\n",
    )];

    const ALERTS_DRIVER: &'static str = "_requests = []\n\
         def _web(text):\n\
         \x20   request = json.loads(text)\n\
         \x20   _requests.append(request)\n\
         \x20   return json.dumps({'value': request['call'] == 'supported'})\n\
         _TacPythonRuntime.connect(_emitted.append, None, web=_web)\n\
         _report = {'init': _ask('stamp', {'op': 'init', 'props': {}})}\n\
         _report['turn_on'] = _ask('stamp', {'op': 'call', 'name': 'turnOn', 'args': []})\n\
         _report['heard'] = _ask('stamp', {'op': 'event', 'name': 'subscribed', 'value': {'endpoint': 'https://push.example/1', 'p256dh': 'key', 'auth': 'secret', 'expirationTime': 0.0}})\n\
         _report['endpoint'] = _ask('stamp', {'op': 'get', 'name': 'endpoint'})\n\
         _report['pushed'] = _ask('stamp', {'op': 'event', 'name': 'received', 'value': {'tag': 'mail-7', 'path': '/mail/7', 'data': '{\"thread\":7}'}})\n\
         _report['received'] = _ask('stamp', {'op': 'get', 'name': 'endpoint'})\n\
         _report['requests'] = [[item['api'], item['call'], item['args']] for item in _requests]\n";

    const SPACE: [(&'static str, &'static str); 1] = [(
        "client/services/StampService.py",
        "from typing import Annotated\n\n\
         @service\n\
         class StampService:\n\
         \x20   storage_space: Annotated[StorageSpace, needs]\n\
         \x20   usage: float = 0.0\n\
         \x20   kept: bool = False\n\n\
         \x20   def measure(self) -> None:\n\
         \x20       self.storage_space.estimate()\n\
         \x20       self.storage_space.persist()\n\n\
         \x20   @on_event\n\
         \x20   def estimated(self, estimated: StorageEstimated) -> None:\n\
         \x20       self.usage = estimated.usage\n\n\
         \x20   @on_event\n\
         \x20   def persisted(self, persisted: StoragePersisted) -> None:\n\
         \x20       self.kept = persisted.persisted\n",
    )];

    const SPACE_DRIVER: &'static str = "_requests = []\n\
         def _web(text):\n\
         \x20   _requests.append(json.loads(text))\n\
         \x20   return json.dumps({'value': None})\n\
         _TacPythonRuntime.connect(_emitted.append, None, web=_web)\n\
         _report = {'init': _ask('stamp', {'op': 'init', 'props': {}})}\n\
         _report['measure'] = _ask('stamp', {'op': 'call', 'name': 'measure', 'args': []})\n\
         _report['estimated'] = _ask('stamp', {'op': 'event', 'name': 'estimated', 'value': {'usage': 2048.0, 'quota': 4096.0, 'persisted': False}})\n\
         _report['persisted'] = _ask('stamp', {'op': 'event', 'name': 'persisted', 'value': {'persisted': True}})\n\
         _report['usage'] = _ask('stamp', {'op': 'get', 'name': 'usage'})\n\
         _report['kept'] = _ask('stamp', {'op': 'get', 'name': 'kept'})\n\
         _report['requests'] = [[item['api'], item['call'], item['args']] for item in _requests]\n";

    const PASSKEYS: [(&'static str, &'static str); 1] = [(
        "client/services/StampService.py",
        "from typing import Annotated\n\n\
         @service\n\
         class StampService:\n\
         \x20   passkeys: Annotated[Passkeys, needs]\n\
         \x20   ready: bool = False\n\
         \x20   created: str = ''\n\
         \x20   failure: str = ''\n\n\
         \x20   def enroll(self) -> None:\n\
         \x20       self.ready = self.passkeys.supported()\n\
         \x20       self.passkeys.check()\n\
         \x20       self.passkeys.create('{}', '')\n\
         \x20       self.passkeys.get('{}', 'unlock')\n\
         \x20       self.passkeys.offer('{}', '')\n\
         \x20       self.passkeys.cancel()\n\n\
         \x20   @on_event\n\
         \x20   def created_key(self, passkey: PasskeyCreated) -> None:\n\
         \x20       self.created = passkey.credentialJson + ' ' + passkey.prfKey\n\n\
         \x20   @on_event\n\
         \x20   def failed(self, failed: PasskeyFailed) -> None:\n\
         \x20       self.failure = f'{failed.call} {failed.reason}'\n",
    )];

    const PASSKEYS_DRIVER: &'static str = "_requests = []\n\
         def _web(text):\n\
         \x20   request = json.loads(text)\n\
         \x20   _requests.append(request)\n\
         \x20   return json.dumps({'value': request['call'] == 'supported' or None})\n\
         _TacPythonRuntime.connect(_emitted.append, None, web=_web)\n\
         _report = {'init': _ask('stamp', {'op': 'init', 'props': {}})}\n\
         _report['enroll'] = _ask('stamp', {'op': 'call', 'name': 'enroll', 'args': []})\n\
         _report['heard'] = _ask('stamp', {'op': 'event', 'name': 'created_key', 'value': {'credentialJson': '{\"id\":\"AQ\"}', 'prfKey': 'unlock', 'prfSecondKey': ''}})\n\
         _report['failed'] = _ask('stamp', {'op': 'event', 'name': 'failed', 'value': {'call': 'get', 'reason': 'cancelled', 'message': 'closed'}})\n\
         _report['ready'] = _ask('stamp', {'op': 'get', 'name': 'ready'})\n\
         _report['created'] = _ask('stamp', {'op': 'get', 'name': 'created'})\n\
         _report['failure'] = _ask('stamp', {'op': 'get', 'name': 'failure'})\n\
         _report['requests'] = [[item['api'], item['call'], item['args']] for item in _requests]\n";

    const MEDIA: [(&'static str, &'static str); 1] = [(
        "client/services/StampService.py",
        "from typing import Annotated\n\n\
         @service\n\
         class StampService:\n\
         \x20   media: Annotated[Media, needs]\n\
         \x20   ready: bool = False\n\
         \x20   started: str = ''\n\
         \x20   failure: str = ''\n\n\
         \x20   def start(self) -> None:\n\
         \x20       self.ready = self.media.supported('capture')\n\
         \x20       self.media.capture_microphone('mic', '', True)\n\n\
         \x20   def refuse(self) -> None:\n\
         \x20       try:\n\
         \x20           self.media.capture_camera('cam', '', 'low')\n\
         \x20       except RuntimeError:\n\
         \x20           return\n\n\
         \x20   @on_event\n\
         \x20   def track_started(self, track: MediaTrackStarted) -> None:\n\
         \x20       self.started = f'{track.track} {track.kind} {track.label}'\n\n\
         \x20   @on_event\n\
         \x20   def failed(self, failed: MediaFailed) -> None:\n\
         \x20       self.failure = f'{failed.call} {failed.reason}'\n",
    )];

    const MEDIA_DRIVER: &'static str = "_requests = []\n\
         def _web(text):\n\
         \x20   request = json.loads(text)\n\
         \x20   _requests.append(request)\n\
         \x20   if request['call'] == 'captureCamera':\n\
         \x20       return json.dumps({'error': 'The camera browser API is not granted.'})\n\
         \x20   return json.dumps({'value': request['call'] == 'supported' or None})\n\
         _TacPythonRuntime.connect(_emitted.append, None, web=_web)\n\
         _report = {'init': _ask('stamp', {'op': 'init', 'props': {}})}\n\
         _report['start'] = _ask('stamp', {'op': 'call', 'name': 'start', 'args': []})\n\
         _report['refuse'] = _ask('stamp', {'op': 'call', 'name': 'refuse', 'args': []})\n\
         _report['heard'] = _ask('stamp', {'op': 'event', 'name': 'track_started', 'value': {'track': 'mic', 'kind': 'audio', 'device': 'mic-1', 'label': 'Built-in', 'width': 0, 'height': 0}})\n\
         _report['failed'] = _ask('stamp', {'op': 'event', 'name': 'failed', 'value': {'track': 'cam', 'call': 'captureCamera', 'reason': 'denied', 'message': 'The person or the system did not allow this device.'}})\n\
         _report['ready'] = _ask('stamp', {'op': 'get', 'name': 'ready'})\n\
         _report['started'] = _ask('stamp', {'op': 'get', 'name': 'started'})\n\
         _report['failure'] = _ask('stamp', {'op': 'get', 'name': 'failure'})\n\
         _report['requests'] = [[item['api'], item['call'], item['args']] for item in _requests]\n";

    const CODE_SCANNER: [(&'static str, &'static str); 1] = [(
        "client/services/StampService.py",
        "from typing import Annotated\n\n\
         @service\n\
         class StampService:\n\
         \x20   code_scanner: Annotated[CodeScanner, needs]\n\
         \x20   ready: bool = False\n\
         \x20   linked: str = ''\n\
         \x20   failure: str = ''\n\n\
         \x20   def link(self) -> None:\n\
         \x20       self.ready = self.code_scanner.supported()\n\
         \x20       self.code_scanner.scan()\n\
         \x20       self.code_scanner.cancel()\n\n\
         \x20   @on_event\n\
         \x20   def scanned(self, scanned: CodeScanned) -> None:\n\
         \x20       self.linked = scanned.text\n\n\
         \x20   @on_event\n\
         \x20   def failed(self, failed: ScanFailed) -> None:\n\
         \x20       self.failure = failed.reason\n",
    )];

    const CODE_SCANNER_DRIVER: &'static str = "_requests = []\n\
         def _web(text):\n\
         \x20   request = json.loads(text)\n\
         \x20   _requests.append(request)\n\
         \x20   return json.dumps({'value': request['call'] == 'supported' or None})\n\
         _TacPythonRuntime.connect(_emitted.append, None, web=_web)\n\
         _report = {'init': _ask('stamp', {'op': 'init', 'props': {}})}\n\
         _report['link'] = _ask('stamp', {'op': 'call', 'name': 'link', 'args': []})\n\
         _report['heard'] = _ask('stamp', {'op': 'event', 'name': 'scanned', 'value': {'text': 'tachyon-link:demo'}})\n\
         _report['failed'] = _ask('stamp', {'op': 'event', 'name': 'failed', 'value': {'reason': 'denied'}})\n\
         _report['ready'] = _ask('stamp', {'op': 'get', 'name': 'ready'})\n\
         _report['linked'] = _ask('stamp', {'op': 'get', 'name': 'linked'})\n\
         _report['failure'] = _ask('stamp', {'op': 'get', 'name': 'failure'})\n\
         _report['requests'] = [[item['api'], item['call'], item['args']] for item in _requests]\n";

    const LOCKS: [(&'static str, &'static str); 1] = [(
        "client/services/StampService.py",
        "from typing import Annotated\n\n\
         @service\n\
         class StampService:\n\
         \x20   locks: Annotated[Locks, needs]\n\
         \x20   held: str = ''\n\n\
         \x20   def take(self) -> None:\n\
         \x20       self.locks.request('outbox')\n\n\
         \x20   def give(self) -> None:\n\
         \x20       self.locks.release('outbox')\n\n\
         \x20   @on_event\n\
         \x20   def granted(self, granted: LockGranted) -> None:\n\
         \x20       self.held = granted.name\n",
    )];

    const LOCKS_DRIVER: &'static str = "_requests = []\n\
         def _web(text):\n\
         \x20   _requests.append(json.loads(text))\n\
         \x20   return json.dumps({'value': None})\n\
         _TacPythonRuntime.connect(_emitted.append, None, web=_web)\n\
         _report = {'init': _ask('stamp', {'op': 'init', 'props': {}})}\n\
         _report['take'] = _ask('stamp', {'op': 'call', 'name': 'take', 'args': []})\n\
         _report['granted'] = _ask('stamp', {'op': 'event', 'name': 'granted', 'value': {'name': 'outbox'}})\n\
         _report['held'] = _ask('stamp', {'op': 'get', 'name': 'held'})\n\
         _report['give'] = _ask('stamp', {'op': 'call', 'name': 'give', 'args': []})\n\
         _report['requests'] = [[item['api'], item['call'], item['args']] for item in _requests]\n";

    const CRYPTO: [(&'static str, &'static str); 1] = [(
        "client/services/StampService.py",
        "from typing import Annotated\n\n\
         @service\n\
         class StampService:\n\
         \x20   crypto: Annotated[Crypto, needs]\n\
         \x20   ready: bool = False\n\
         \x20   request: str = ''\n\
         \x20   made: str = ''\n\n\
         \x20   def start(self) -> None:\n\
         \x20       self.ready = self.crypto.supported()\n\
         \x20       self.request = self.crypto.check()\n\
         \x20       self.crypto.make_key_pair('device', 'ed25519', True)\n\
         \x20       self.crypto.public_key('device')\n\
         \x20       self.crypto.sign('device', 'AQI')\n\
         \x20       self.crypto.verify('pub', 'AQI', 'sig')\n\
         \x20       self.crypto.agree('device', 'pub', 's', 'i', 'shared', 'encrypt', False)\n\
         \x20       self.crypto.derive_key('root', 's', 'i', 'next', 'derive', True)\n\
         \x20       self.crypto.import_key('root', 'secret', 'derive', False)\n\
         \x20       self.crypto.from_code('backup', 'code', 'salt', 'encrypt', True)\n\
         \x20       self.crypto.encrypt('backup', 'AQI', 'aad')\n\
         \x20       self.crypto.decrypt('backup', 'sealed', 'aad')\n\
         \x20       self.crypto.hkdf('AQI', 's', 'i', 4)\n\
         \x20       self.crypto.hash('AQI')\n\
         \x20       self.crypto.forget('device')\n\
         \x20       self.crypto.forget_all()\n\n\
         \x20   @on_event\n\
         \x20   def made_key(self, made: CryptoKeyMade) -> None:\n\
         \x20       self.made = f'{made.request} {made.key} {made.publicKey}'\n",
    )];

    const CRYPTO_DRIVER: &'static str = "_requests = []\n\
         def _web(text):\n\
         \x20   request = json.loads(text)\n\
         \x20   _requests.append(request)\n\
         \x20   return json.dumps({'value': True if request['call'] == 'supported' else 'crypto-' + str(len(_requests))})\n\
         _TacPythonRuntime.connect(_emitted.append, None, web=_web)\n\
         _report = {'init': _ask('stamp', {'op': 'init', 'props': {}})}\n\
         _report['start'] = _ask('stamp', {'op': 'call', 'name': 'start', 'args': []})\n\
         _report['heard'] = _ask('stamp', {'op': 'event', 'name': 'made_key', 'value': {'request': 'crypto-3', 'key': 'device', 'publicKey': 'AQI'}})\n\
         _report.update({name: _ask('stamp', {'op': 'get', 'name': name}) for name in ['ready', 'request', 'made']})\n\
         _report['requests'] = [[item['api'], item['call'], item['args']] for item in _requests]\n";

    const BLOBS: [(&'static str, &'static str); 1] = [(
        "client/services/StampService.py",
        "from typing import Annotated\n\n\
         @service\n\
         class StampService:\n\
         \x20   blobs: Annotated[Blobs, needs]\n\
         \x20   shown: str = ''\n\
         \x20   saved: str = ''\n\n\
         \x20   def keep(self) -> str:\n\
         \x20       self.blobs.save_held('file-1', 'notes/a')\n\
         \x20       self.blobs.download('/files/b', 'notes/b', '')\n\
         \x20       self.blobs.list('notes/')\n\
         \x20       self.blobs.read('notes/a', 0, 5)\n\
         \x20       self.blobs.open('notes/a')\n\
         \x20       self.shown = self.blobs.url('notes/a')\n\
         \x20       self.blobs.close('notes/a')\n\
         \x20       upload = self.blobs.upload('notes/a', 'PUT', '/uploads', '')\n\
         \x20       self.blobs.cancel(upload)\n\
         \x20       self.blobs.remove('notes/a')\n\
         \x20       return upload\n\n\
         \x20   @on_event\n\
         \x20   def kept(self, saved: BlobSaved) -> None:\n\
         \x20       self.saved = f'{saved.key} {saved.bytes} {saved.media} {saved.sha256}'\n",
    )];

    const BLOBS_DRIVER: &'static str = "_requests = []\n\
         def _web(text):\n\
         \x20   request = json.loads(text)\n\
         \x20   _requests.append(request)\n\
         \x20   answers = {'url': 'blob:notes/a', 'upload': 'upload-1'}\n\
         \x20   return json.dumps({'value': answers.get(request['call'])})\n\
         _TacPythonRuntime.connect(_emitted.append, None, web=_web)\n\
         _report = {'init': _ask('stamp', {'op': 'init', 'props': {}})}\n\
         _report['keep'] = _ask('stamp', {'op': 'call', 'name': 'keep', 'args': []})\n\
         _report['heard'] = _ask('stamp', {'op': 'event', 'name': 'kept', 'value': {'key': 'notes/a', 'bytes': 5.0, 'media': 'text/plain', 'sha256': 'ab12'}})\n\
         _report['shown'] = _ask('stamp', {'op': 'get', 'name': 'shown'})\n\
         _report['saved'] = _ask('stamp', {'op': 'get', 'name': 'saved'})\n\
         _report['requests'] = [[item['api'], item['call'], item['args']] for item in _requests]\n";

    const PEERS: [(&'static str, &'static str); 1] = [(
        "client/services/LinkService.py",
        "from typing import Annotated\n\n\
         @service\n\
         class LinkService:\n\
         \x20   peers: Annotated[Peers, needs]\n\
         \x20   ready: bool = False\n\
         \x20   queued: bool = False\n\
         \x20   connection: str = ''\n\
         \x20   channel: str = ''\n\
         \x20   message: str = ''\n\n\
         \x20   def start(self) -> None:\n\
         \x20       self.ready = self.peers.supported()\n\
         \x20       self.connection = self.peers.open('user', 'pass')\n\
         \x20       self.peers.offer(self.connection)\n\
         \x20       self.peers.answer(self.connection, 'offer sdp')\n\
         \x20       self.peers.accept(self.connection, 'answer sdp')\n\
         \x20       self.peers.add_candidate(self.connection, '')\n\
         \x20       self.peers.restart(self.connection)\n\
         \x20       self.channel = self.peers.open_channel(self.connection, 'chat', False)\n\
         \x20       self.queued = self.peers.send(self.connection, self.channel, 'AQI')\n\
         \x20       self.peers.close_channel(self.connection, self.channel)\n\
         \x20       self.peers.close(self.connection)\n\n\
         \x20   @on_event\n\
         \x20   def received(self, message: PeerMessage) -> None:\n\
         \x20       self.message = f'{message.channel} {message.data}'\n",
    )];

    const PEERS_DRIVER: &'static str = "_requests = []\n\
         _answers = {'open': 'peer-1', 'openChannel': 'channel-1', 'send': True, 'supported': True}\n\
         def _web(text):\n\
         \x20   request = json.loads(text)\n\
         \x20   _requests.append(request)\n\
         \x20   return json.dumps({'value': _answers.get(request['call'])})\n\
         _TacPythonRuntime.connect(_emitted.append, None, web=_web)\n\
         _report = {'init': _ask('link', {'op': 'init', 'props': {}})}\n\
         _report['start'] = _ask('link', {'op': 'call', 'name': 'start', 'args': []})\n\
         _report['heard'] = _ask('link', {'op': 'event', 'name': 'received', 'value': {'connection': 'peer-1', 'channel': 'channel-1', 'data': '-_8'}})\n\
         _report.update({name: _ask('link', {'op': 'get', 'name': name}) for name in ['ready', 'queued', 'connection', 'channel', 'message']})\n\
         _report['requests'] = [[item['api'], item['call'], item['args']] for item in _requests]\n";

    const RECORDER: [(&'static str, &'static str); 1] = [(
        "client/services/RecordService.py",
        "from typing import Annotated\n\n\
         @service\n\
         class RecordService:\n\
         \x20   recorder: Annotated[Recorder, needs]\n\
         \x20   ready: bool = False\n\
         \x20   saved: bool = False\n\
         \x20   began: str = ''\n\
         \x20   ended: str = ''\n\n\
         \x20   def start(self) -> None:\n\
         \x20       self.ready = self.recorder.supported()\n\
         \x20       self.recorder.start('meeting', 'mic', 'cam', 'Meeting', '')\n\
         \x20       self.recorder.add_audio('meeting', 'guest')\n\
         \x20       self.recorder.remove_audio('meeting', 'mic')\n\
         \x20       self.recorder.show_video('meeting', 'screen')\n\
         \x20       self.recorder.pause('meeting')\n\
         \x20       self.recorder.resume('meeting')\n\
         \x20       self.recorder.stop('meeting')\n\n\
         \x20   @on_event\n\
         \x20   def started(self, started: RecordingStarted) -> None:\n\
         \x20       self.began = f'{started.recording} {started.format} {started.fileName}'\n\n\
         \x20   @on_event\n\
         \x20   def stopped(self, stopped: RecordingStopped) -> None:\n\
         \x20       self.ended = stopped.recording\n\
         \x20       self.saved = stopped.bytes > 0\n",
    )];

    const RECORDER_DRIVER: &'static str = "_requests = []\n\
         _answers = {'supported': True}\n\
         def _web(text):\n\
         \x20   request = json.loads(text)\n\
         \x20   _requests.append(request)\n\
         \x20   return json.dumps({'value': _answers.get(request['call'])})\n\
         _TacPythonRuntime.connect(_emitted.append, None, web=_web)\n\
         _report = {'init': _ask('record', {'op': 'init', 'props': {}})}\n\
         _report['start'] = _ask('record', {'op': 'call', 'name': 'start', 'args': []})\n\
         _report['started'] = _ask('record', {'op': 'event', 'name': 'started', 'value': {'recording': 'meeting', 'format': 'webm', 'fileName': 'Meeting.webm'}})\n\
         _report['stopped'] = _ask('record', {'op': 'event', 'name': 'stopped', 'value': {'recording': 'meeting', 'bytes': 2048, 'seconds': 3}})\n\
         _report.update({name: _ask('record', {'op': 'get', 'name': name}) for name in ['ready', 'saved', 'began', 'ended']})\n\
         _report['requests'] = [[item['api'], item['call'], item['args']] for item in _requests]\n";

    const ATTACH: [(&'static str, &'static str); 1] = [(
        "client/services/AttachService.py",
        "from typing import Annotated\n\n\
         @service\n\
         class AttachService:\n\
         \x20   files: Annotated[Files, needs]\n\
         \x20   name: str = ''\n\n\
         \x20   def choose(self) -> None:\n\
         \x20       self.files.pick('.txt', True)\n\n\
         \x20   def store(self) -> str:\n\
         \x20       self.files.read('file-1', 0, 3)\n\
         \x20       upload = self.files.upload('file-1', 'PUT', '/uploads', 'content-type: text/plain')\n\
         \x20       self.files.cancel(upload)\n\
         \x20       self.files.release('file-1')\n\
         \x20       return upload\n\n\
         \x20   @on_event\n\
         \x20   def picked(self, picked: FilePicked) -> None:\n\
         \x20       self.name = f'{picked.name} {picked.media} {picked.sha256}'\n",
    )];

    const FILES_DRIVER: &'static str = "_requests = []\n\
         def _web(text):\n\
         \x20   request = json.loads(text)\n\
         \x20   _requests.append(request)\n\
         \x20   return json.dumps({'value': 'upload-1' if request['call'] == 'upload' else None})\n\
         _TacPythonRuntime.connect(_emitted.append, None, web=_web)\n\
         _call = lambda name: _ask('attach', {'op': 'call', 'name': name, 'args': []})\n\
         _report = {'init': _ask('attach', {'op': 'init', 'props': {}})}\n\
         _report.update({name: _call(name) for name in ['choose', 'store']})\n\
         _report['heard'] = _ask('attach', {'op': 'event', 'name': 'picked', 'value': {'id': 'file-1', 'name': 'a.txt', 'size': 3, 'media': 'text/plain', 'sha256': 'ab12', 'index': 0, 'count': 1}})\n\
         _report['name'] = _ask('attach', {'op': 'get', 'name': 'name'})\n\
         _report['requests'] = [[item['api'], item['call'], item['args']] for item in _requests]\n";

    fn provider(source: &str) -> PythonProviderSource {
        PythonProviderSource::read(Path::new("client/services/StampService.py"), source)
            .unwrap_or_else(|error| panic!("provider: {error:?}"))
    }

    fn models() -> ModelTable {
        let root = tempfile::tempdir().unwrap_or_else(|error| panic!("project: {error}"));
        ModelTable::read_realm(root.path(), "client", "py")
            .unwrap_or_else(|error| panic!("models: {error}"))
    }
}

#[test]
fn every_shared_browser_api_has_a_python_client() {
    for name in WebApiClients::TYPE_NAMES {
        assert!(PythonBrowserApis::is_client(name), "{name}");
    }
    let source = PythonBrowserApis::source();
    for name in WebApiClients::TYPE_NAMES {
        assert!(source.contains(&format!("class {name}:")), "{name}");
    }
}

#[test]
fn python_needs_browser_api_fields_are_given_by_the_page() {
    let provider = BrowserApiPage::provider(
        "from typing import Annotated\n\n@service\nclass StampService:\n    clock: Annotated[Clock, needs]\n    label: str = ''\n",
    );
    let description = provider
        .describe(&BTreeSet::new(), &BrowserApiPage::models())
        .unwrap_or_else(|error| panic!("browser API binding: {error:?}"));
    assert_eq!(
        description["constructor"],
        json!([{"browserApi": "Clock", "name": "clock"}])
    );
    assert!(
        description["fields"].get("clock").is_none(),
        "{description}"
    );
    assert_eq!(description["fields"]["label"]["shape"], "text");
}

#[test]
fn a_python_needs_all_browser_api_field_is_given_by_the_page() {
    let provider = BrowserApiPage::provider(
        "@service\n@needs_all\nclass StampService:\n    random: SecureRandom\n    title: str\n",
    );
    let description = provider
        .describe(&BTreeSet::new(), &BrowserApiPage::models())
        .unwrap_or_else(|error| panic!("needs all binding: {error:?}"));
    assert_eq!(
        description["constructor"][0],
        json!({"browserApi": "SecureRandom", "name": "random"})
    );
    assert_eq!(description["constructor"][1]["shape"], "text");
}

#[test]
fn a_python_browser_api_field_without_needs_says_how_to_mark_it() {
    let provider = BrowserApiPage::provider(
        "@service\nclass StampService:\n    clock: Clock\n    label: str = ''\n",
    );
    let failure = provider
        .describe(&BTreeSet::new(), &BrowserApiPage::models())
        .err()
        .unwrap_or_else(|| panic!("a plain field is not given by the page"));
    assert_eq!(failure.diagnostics()[0].code.number(), 1605, "{failure}");
    assert!(
        failure.to_string().contains("Annotated[Clock, needs]"),
        "{failure}"
    );
}

#[test]
fn a_needs_all_browser_api_field_is_injected_instead_of_a_page_property() {
    let root = tempfile::tempdir().unwrap_or_else(|error| panic!("project: {error}"));
    let path = root.path().join("client/services/StampService.py");
    std::fs::create_dir_all(path.parent().unwrap_or(root.path()))
        .unwrap_or_else(|error| panic!("folder: {error}"));
    std::fs::write(
        &path,
        "@service\n@needs_all\nclass StampService:\n    clock: Clock\n    title: str\n",
    )
    .unwrap_or_else(|error| panic!("source: {error}"));
    let registry = crate::template::ServiceRegistry::discover(root.path())
        .unwrap_or_else(|error| panic!("registry: {error:?}"));
    let service = registry
        .get("stamp")
        .unwrap_or_else(|| panic!("stamp service"));
    assert_eq!(service.required(), ["title"]);
    assert_eq!(service.injected(), ["clock"]);
}

#[test]
fn python_services_reach_every_browser_api_through_the_page() {
    if !PythonPage::has_python() {
        return;
    }
    let report = PythonPage::run(&BrowserApiPage::STAMP, &["stamp"], BrowserApiPage::DRIVER);
    assert_eq!(
        report["init"]["value"]["fields"],
        json!(["place"]),
        "{report}"
    );
    assert_eq!(
        report["times"],
        json!({"value": "1000.0 5.5 Europe/Paris"}),
        "{report}"
    );
    assert_eq!(report["random"], json!({"value": "[1, 2, 3, 4] uuid-1"}));
    assert_eq!(
        report["status"],
        json!({"value": "False True dark reduce fr"})
    );
    assert_eq!(report["consent"], json!({"value": "granted"}), "{report}");
    assert_eq!(report["window"], json!({"value": true}), "{report}");
    assert_eq!(report["dialog"], json!({"value": null}), "{report}");
    assert_eq!(
        report["refused"],
        json!({"value": "At most 65536 random bytes."})
    );
    assert_eq!(report["heard"], json!({"value": null}), "{report}");
    assert_eq!(report["place"], json!({"value": "1.5,2.5"}), "{report}");
    assert_eq!(
        report["requests"],
        json!([
            ["clock", "now", []],
            ["clock", "monotonic", []],
            ["clock", "timeZone", []],
            ["secureRandom", "bytes", [4]],
            ["secureRandom", "uuid", []],
            ["connectivity", "online", []],
            ["pageVisibility", "visible", []],
            ["preferences", "scheme", []],
            ["preferences", "motion", []],
            ["preferences", "language", []],
            ["clipboard", "writeText", ["atlas"]],
            ["clipboard", "readText", []],
            [
                "share",
                "open",
                ["Atlas", "A map", "https://example.com/atlas"]
            ],
            ["notifications", "requestPermission", []],
            ["notifications", "show", ["Atlas", "Ready"]],
            ["geolocation", "currentPosition", []],
            ["notifications", "permission", []],
            ["windowControls", "minimize", []],
            ["windowControls", "maximize", []],
            ["windowControls", "fullscreen", []],
            ["windowControls", "close", []],
            ["windowControls", "resize", [800, 600]],
            ["windowControls", "setTitle", ["Atlas"]],
            ["windowControls", "granted", ["close"]],
            ["focus", "trap", ["dialog"]],
            ["focus", "move", ["name"]],
            ["focus", "release", []],
            ["secureRandom", "bytes", [65537]],
        ]),
        "{report}"
    );
}

#[test]
fn a_python_web_service_subscribes_to_web_push() {
    if !PythonPage::has_python() {
        return;
    }
    let report = PythonPage::run(
        &BrowserApiPage::ALERTS,
        &["stamp"],
        BrowserApiPage::ALERTS_DRIVER,
    );
    assert_eq!(report["turn_on"], json!({"value": true}), "{report}");
    assert_eq!(report["heard"], json!({"value": null}), "{report}");
    assert_eq!(
        report["endpoint"],
        json!({"value": "https://push.example/1"}),
        "{report}"
    );
    assert_eq!(report["pushed"], json!({"value": null}), "{report}");
    assert_eq!(
        report["received"],
        json!({"value": "mail-7 /mail/7 {\"thread\":7}"}),
        "{report}"
    );
    assert_eq!(
        report["requests"],
        json!([
            ["push", "subscribe", ["server-key"]],
            ["push", "subscription", []],
            ["push", "unsubscribe", []],
            ["push", "supported", []],
        ]),
        "{report}"
    );
}

#[test]
fn a_python_web_service_estimates_and_persists_storage() {
    if !PythonPage::has_python() {
        return;
    }
    let report = PythonPage::run(
        &BrowserApiPage::SPACE,
        &["stamp"],
        BrowserApiPage::SPACE_DRIVER,
    );
    assert_eq!(report["measure"], json!({"value": null}), "{report}");
    assert_eq!(report["estimated"], json!({"value": null}), "{report}");
    assert_eq!(report["persisted"], json!({"value": null}), "{report}");
    assert_eq!(report["usage"], json!({"value": 2048.0}), "{report}");
    assert_eq!(report["kept"], json!({"value": true}), "{report}");
    assert_eq!(
        report["requests"],
        json!([
            ["storageSpace", "estimate", []],
            ["storageSpace", "persist", []],
        ]),
        "{report}"
    );
}

#[test]
fn a_python_web_service_creates_and_uses_passkeys() {
    if !PythonPage::has_python() {
        return;
    }
    let report = PythonPage::run(
        &BrowserApiPage::PASSKEYS,
        &["stamp"],
        BrowserApiPage::PASSKEYS_DRIVER,
    );
    assert_eq!(report["enroll"], json!({"value": null}), "{report}");
    assert_eq!(report["ready"], json!({"value": true}), "{report}");
    assert_eq!(
        report["created"],
        json!({"value": "{\"id\":\"AQ\"} unlock"}),
        "{report}"
    );
    assert_eq!(
        report["failure"],
        json!({"value": "get cancelled"}),
        "{report}"
    );
    assert_eq!(
        report["requests"],
        json!([
            ["passkeys", "supported", []],
            ["passkeys", "check", []],
            ["passkeys", "create", ["{}", ""]],
            ["passkeys", "get", ["{}", "unlock"]],
            ["passkeys", "offer", ["{}", ""]],
            ["passkeys", "cancel", []],
        ]),
        "{report}"
    );
}

#[test]
fn a_python_web_service_captures_media_and_hears_media_events() {
    if !PythonPage::has_python() {
        return;
    }
    let report = PythonPage::run(
        &BrowserApiPage::MEDIA,
        &["stamp"],
        BrowserApiPage::MEDIA_DRIVER,
    );
    assert_eq!(report["start"], json!({"value": null}), "{report}");
    assert_eq!(report["refuse"], json!({"value": null}), "{report}");
    assert_eq!(report["ready"], json!({"value": true}), "{report}");
    assert_eq!(
        report["started"],
        json!({"value": "mic audio Built-in"}),
        "{report}"
    );
    assert_eq!(
        report["failure"],
        json!({"value": "captureCamera denied"}),
        "{report}"
    );
    assert_eq!(
        report["requests"],
        json!([
            ["media", "supported", ["capture"]],
            ["media", "captureMicrophone", ["mic", "", true]],
            ["media", "captureCamera", ["cam", "", "low"]],
        ]),
        "{report}"
    );
}

#[test]
fn a_python_web_service_scans_a_code() {
    if !PythonPage::has_python() {
        return;
    }
    let report = PythonPage::run(
        &BrowserApiPage::CODE_SCANNER,
        &["stamp"],
        BrowserApiPage::CODE_SCANNER_DRIVER,
    );
    assert_eq!(report["link"], json!({"value": null}), "{report}");
    assert_eq!(report["ready"], json!({"value": true}), "{report}");
    assert_eq!(
        report["linked"],
        json!({"value": "tachyon-link:demo"}),
        "{report}"
    );
    assert_eq!(report["failure"], json!({"value": "denied"}), "{report}");
    assert_eq!(
        report["requests"],
        json!([
            ["codeScanner", "supported", []],
            ["codeScanner", "scan", []],
            ["codeScanner", "cancel", []]
        ]),
        "{report}"
    );
}

#[test]
fn a_python_web_service_signs_and_derives_with_crypto() {
    if !PythonPage::has_python() {
        return;
    }
    let report = PythonPage::run(
        &BrowserApiPage::CRYPTO,
        &["stamp"],
        BrowserApiPage::CRYPTO_DRIVER,
    );
    assert_eq!(report["start"], json!({"value": null}), "{report}");
    for (name, value) in [
        ("ready", json!(true)),
        ("request", json!("crypto-2")),
        ("made", json!("crypto-3 device AQI")),
    ] {
        assert_eq!(report[name], json!({ "value": value }), "{name}: {report}");
    }
    assert_eq!(
        report["requests"],
        json!([
            ["crypto", "supported", []],
            ["crypto", "check", []],
            ["crypto", "makeKeyPair", ["device", "ed25519", true]],
            ["crypto", "publicKey", ["device"]],
            ["crypto", "sign", ["device", "AQI"]],
            ["crypto", "verify", ["pub", "AQI", "sig"]],
            [
                "crypto",
                "agree",
                ["device", "pub", "s", "i", "shared", "encrypt", false]
            ],
            [
                "crypto",
                "deriveKey",
                ["root", "s", "i", "next", "derive", true]
            ],
            ["crypto", "importKey", ["root", "secret", "derive", false]],
            [
                "crypto",
                "fromCode",
                ["backup", "code", "salt", "encrypt", true]
            ],
            ["crypto", "encrypt", ["backup", "AQI", "aad"]],
            ["crypto", "decrypt", ["backup", "sealed", "aad"]],
            ["crypto", "hkdf", ["AQI", "s", "i", 4]],
            ["crypto", "hash", ["AQI"]],
            ["crypto", "forget", ["device"]],
            ["crypto", "forgetAll", []],
        ]),
        "{report}"
    );
}

#[test]
fn a_python_web_service_keeps_and_uses_blobs() {
    if !PythonPage::has_python() {
        return;
    }
    let report = PythonPage::run(
        &BrowserApiPage::BLOBS,
        &["stamp"],
        BrowserApiPage::BLOBS_DRIVER,
    );
    assert_eq!(report["keep"], json!({"value": "upload-1"}), "{report}");
    assert_eq!(
        report["shown"],
        json!({"value": "blob:notes/a"}),
        "{report}"
    );
    assert_eq!(
        report["saved"],
        json!({"value": "notes/a 5.0 text/plain ab12"}),
        "{report}"
    );
    assert_eq!(
        report["requests"],
        json!([
            ["blobs", "saveHeld", ["file-1", "notes/a"]],
            ["blobs", "download", ["/files/b", "notes/b", ""]],
            ["blobs", "list", ["notes/"]],
            ["blobs", "read", ["notes/a", 0, 5]],
            ["blobs", "open", ["notes/a"]],
            ["blobs", "url", ["notes/a"]],
            ["blobs", "close", ["notes/a"]],
            ["blobs", "upload", ["notes/a", "PUT", "/uploads", ""]],
            ["blobs", "cancel", ["upload-1"]],
            ["blobs", "remove", ["notes/a"]],
        ]),
        "{report}"
    );
}

#[test]
fn a_python_web_service_connects_to_a_peer() {
    if !PythonPage::has_python() {
        return;
    }
    let report = PythonPage::run(
        &BrowserApiPage::PEERS,
        &["link"],
        BrowserApiPage::PEERS_DRIVER,
    );
    assert_eq!(report["start"], json!({"value": null}), "{report}");
    for (name, value) in [
        ("ready", json!(true)),
        ("queued", json!(true)),
        ("connection", json!("peer-1")),
        ("channel", json!("channel-1")),
        ("message", json!("channel-1 -_8")),
    ] {
        assert_eq!(report[name], json!({ "value": value }), "{name}: {report}");
    }
    assert_eq!(
        report["requests"],
        json!([
            ["peers", "supported", []],
            ["peers", "open", ["user", "pass"]],
            ["peers", "offer", ["peer-1"]],
            ["peers", "answer", ["peer-1", "offer sdp"]],
            ["peers", "accept", ["peer-1", "answer sdp"]],
            ["peers", "addCandidate", ["peer-1", ""]],
            ["peers", "restart", ["peer-1"]],
            ["peers", "openChannel", ["peer-1", "chat", false]],
            ["peers", "send", ["peer-1", "channel-1", "AQI"]],
            ["peers", "closeChannel", ["peer-1", "channel-1"]],
            ["peers", "close", ["peer-1"]],
        ]),
        "{report}"
    );
}

#[test]
fn a_python_web_service_records_tracks() {
    if !PythonPage::has_python() {
        return;
    }
    let report = PythonPage::run(
        &BrowserApiPage::RECORDER,
        &["record"],
        BrowserApiPage::RECORDER_DRIVER,
    );
    assert_eq!(report["start"], json!({"value": null}), "{report}");
    for (name, value) in [
        ("ready", json!(true)),
        ("saved", json!(true)),
        ("began", json!("meeting webm Meeting.webm")),
        ("ended", json!("meeting")),
    ] {
        assert_eq!(report[name], json!({ "value": value }), "{name}: {report}");
    }
    assert_eq!(
        report["requests"],
        json!([
            ["recorder", "supported", []],
            [
                "recorder",
                "start",
                ["meeting", "mic", "cam", "Meeting", ""]
            ],
            ["recorder", "addAudio", ["meeting", "guest"]],
            ["recorder", "removeAudio", ["meeting", "mic"]],
            ["recorder", "showVideo", ["meeting", "screen"]],
            ["recorder", "pause", ["meeting"]],
            ["recorder", "resume", ["meeting"]],
            ["recorder", "stop", ["meeting"]],
        ]),
        "{report}"
    );
}

#[test]
fn the_python_page_engine_gives_the_runtime_the_web_host() {
    let engine = include_str!("python_host.js");
    assert!(engine.contains("web: (text) => webHost(text)"));
    assert!(engine.contains("hosts?.socket, hosts?.web)"));
}

#[test]
fn python_services_pick_read_and_upload_files_through_the_page() {
    if !PythonPage::has_python() {
        return;
    }
    let report = PythonPage::run(
        &BrowserApiPage::ATTACH,
        &["attach"],
        BrowserApiPage::FILES_DRIVER,
    );
    assert_eq!(report["store"], json!({"value": "upload-1"}), "{report}");
    assert_eq!(
        report["name"],
        json!({"value": "a.txt text/plain ab12"}),
        "{report}"
    );
    assert_eq!(
        report["requests"],
        json!([
            ["files", "pick", [".txt", true]],
            ["files", "read", ["file-1", 0, 3]],
            [
                "files",
                "upload",
                ["file-1", "PUT", "/uploads", "content-type: text/plain"]
            ],
            ["files", "cancel", ["upload-1"]],
            ["files", "release", ["file-1"]],
        ]),
        "{report}"
    );
}

#[test]
fn a_python_web_service_takes_and_releases_a_lock() {
    if !PythonPage::has_python() {
        return;
    }
    let report = PythonPage::run(
        &BrowserApiPage::LOCKS,
        &["stamp"],
        BrowserApiPage::LOCKS_DRIVER,
    );
    assert_eq!(report["take"], json!({"value": null}), "{report}");
    assert_eq!(report["granted"], json!({"value": null}), "{report}");
    assert_eq!(report["held"], json!({"value": "outbox"}), "{report}");
    assert_eq!(report["give"], json!({"value": null}), "{report}");
    assert_eq!(
        report["requests"],
        json!([
            ["locks", "request", ["outbox"]],
            ["locks", "release", ["outbox"]],
        ]),
        "{report}"
    );
}
