pub struct NumberRule {
    pub pointer: &'static str,
    pub property: &'static str,
    pub smallest: u64,
    pub largest: u64,
    pub default: u64,
    pub code: u16,
}
