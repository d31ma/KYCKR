@Validated
class Input {
    @NotNull
    Object id;
    @NotBlank
    @Size({"min":2,"max":8})
    String name;
    @Min(0)
    @Max(10)
    Object price;
}

