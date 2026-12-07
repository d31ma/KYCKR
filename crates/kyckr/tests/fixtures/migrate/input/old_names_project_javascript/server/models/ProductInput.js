@Validated
class ProductInput {
  @NotNull
  id;
  @NotBlank
  @Size({"min":2,"max":8})
  name;
  @Min(0)
  @Max(10)
  price;
}

