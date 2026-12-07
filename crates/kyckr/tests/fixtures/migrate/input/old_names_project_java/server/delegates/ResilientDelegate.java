@Delegate
class ResilientDelegate {
    final Behaviors.Context behaviors;
    int attempts = 0;
    ResilientDelegate(Behaviors.Context behaviors) { this.behaviors = behaviors; }
    @Retryable({"maxRetries":3,"delayMs":0,"multiplier":1,"maxDelayMs":50,"jitterMs":0})
    Object flaky() {
        attempts++;
        if (attempts < 3) {
            throw new IllegalStateException("transient");
        }
        return attempts;
    }
    @ConcurrencyLimit({"limit":2,"policy":"block"})
    Object bounded(Object value) { return value; }
}

