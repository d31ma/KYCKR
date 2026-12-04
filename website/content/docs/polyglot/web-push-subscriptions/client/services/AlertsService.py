from typing import Annotated, ClassVar

@service
class AlertsService:
    _SERVER_KEY: ClassVar[str] = 'BEl62iUYgUivxIkv69yViEuiBIa-Ib9-SkvMeAtA3LFgDzkrxZJjSgSnfckjBJuBkr3qBUYIHBQFLXYp5Nksh8U'
    push: Annotated[Push, needs]
    endpoint: str = ''
    problem: str = ''

    def turn_on(self) -> None:
        self._subscribe()

    def turn_off(self) -> None:
        self._unsubscribe()

    def _subscribe(self) -> None:
        try:
            self.push.subscribe(self._SERVER_KEY)
        except RuntimeError as refusal:
            self.problem = str(refusal)

    def _unsubscribe(self) -> None:
        try:
            self.push.unsubscribe()
        except RuntimeError as refusal:
            self.problem = str(refusal)

    @on_event
    def subscribed(self, subscribed: PushSubscribed) -> None:
        self.endpoint = subscribed.endpoint

    @on_event
    def unsubscribed(self, unsubscribed: PushUnsubscribed) -> None:
        self.endpoint = ''

    @on_event
    def failed(self, failed: BrowserCallFailed) -> None:
        self.problem = failed.message
