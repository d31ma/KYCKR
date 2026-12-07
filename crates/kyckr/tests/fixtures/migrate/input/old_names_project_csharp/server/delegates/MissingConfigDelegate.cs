[Description("Behavior conformance MissingConfigDelegate")]
[Delegate]
public sealed class MissingConfigDelegate {
    public static int Calls;
    private static BehaviorAdapters configure(BehaviorExecution execution) {
        Calls++;
        return ConfigDelegate.configure(execution);
    }
}

