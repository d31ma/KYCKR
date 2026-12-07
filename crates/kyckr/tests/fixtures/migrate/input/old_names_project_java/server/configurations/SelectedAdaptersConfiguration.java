@Configuration
@Profile("test", "development")
@ConditionalOnProperty({"name":"feature.enabled","havingValue":"true","matchIfMissing":false})
class SelectedAdaptersConfiguration {
    static Behaviors.Configuration configure(Behaviors.Execution execution) { return RuntimeAdaptersConfiguration.configure(execution); }
}

