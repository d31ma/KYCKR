[Configuration]
[Profile("development", "test")]
[ConditionalOnProperty({"name":"cache.enabled","havingValue":"true","matchIfMissing":false})]
public sealed class AnnotatedConditionalConfigConfiguration {
    public static int calls = 0;
    public static BehaviorAdapters configure(BehaviorExecution execution) {
        calls++;
        return ConfigDelegate.configure(execution);
    }
}

