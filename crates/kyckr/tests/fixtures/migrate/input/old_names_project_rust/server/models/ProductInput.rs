#[Validated]
pub struct ProductInput {
    #[NotNull]
    #[NotBlank]
    #[Size({"min":2,"max":20})]
    title: String,
    #[Min(1)]
    #[Max(100)]
    quantity: f64,
}

