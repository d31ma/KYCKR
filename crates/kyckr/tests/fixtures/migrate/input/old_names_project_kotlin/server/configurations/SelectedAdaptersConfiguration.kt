@Configuration
@Profile("test", "development")
@ConditionalOnProperty({"name":"feature.enabled","havingValue":"true","matchIfMissing":false})
class SelectedAdaptersConfiguration {
    companion object {
        fun configure(execution: Behaviors.Execution): Behaviors.Configuration { return RuntimeAdaptersConfiguration.configure(execution) }
    }
}

