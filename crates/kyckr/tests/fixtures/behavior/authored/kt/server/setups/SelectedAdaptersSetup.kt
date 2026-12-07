@Setup
@WhenProfile("test", "development")
@WhenSetting({"name":"feature.enabled","havingValue":"true","matchIfMissing":false})
class SelectedAdaptersSetup {
    companion object {
        fun configure(execution: Behaviors.Execution): Behaviors.Configuration { return RuntimeAdaptersSetup.configure(execution) }
    }
}

