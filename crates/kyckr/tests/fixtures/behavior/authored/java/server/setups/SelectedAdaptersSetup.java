@Setup
@WhenProfile("test", "development")
@WhenSetting({"name":"feature.enabled","havingValue":"true","matchIfMissing":false})
class SelectedAdaptersSetup {
    static Behaviors.Configuration configure(Behaviors.Execution execution) { return RuntimeAdaptersSetup.configure(execution); }
}

