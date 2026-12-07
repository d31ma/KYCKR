@Validated
class Input {
    @NotNull
    var id: Any? = null
    @NotBlank
    @Size({"min":2,"max":8})
    var name: String? = null
    @Min(0)
    @Max(10)
    var price: Any? = null
}

