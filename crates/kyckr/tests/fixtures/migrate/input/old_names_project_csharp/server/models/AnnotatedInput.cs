[Validated]
public sealed class AnnotatedInput {
    [NotBlank]
    [Size({"min":2,"max":8})]
    public BehaviorJSON name;
    [NotNull]
    [Min(1)]
    [Max(10)]
    public BehaviorJSON amount;
    [Size({"min":1,"max":2})]
    public BehaviorJSON optional;
    private AnnotatedInput() {
        throw new System.Exception("must not instantiate");
    }
}

