@configuration
@profile("test","development")
@conditional_on_property({"name":"catalog.enabled","havingValue":"true","matchIfMissing":false})
class AdaptersConfiguration:
    @staticmethod
    def configure(execution):
        return {
            'caches': {'catalog': BackendDelegate},
            'http': {'api': BackendDelegate},
            'entities': {'data': BackendDelegate},
            'authorize': BackendDelegate.authorize,
            'authorizeEntity': BackendDelegate.authorize_entity,
        }

