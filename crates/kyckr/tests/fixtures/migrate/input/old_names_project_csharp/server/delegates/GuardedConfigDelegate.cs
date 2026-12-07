[Description("Behavior conformance GuardedConfigDelegate")]
[Delegate]
public sealed class GuardedConfigDelegate {
    public static int Calls;
    private static BehaviorAdapters configure(BehaviorExecution execution) {
        Calls++;
        return ConfigDelegate.configure(execution);
    }
}

