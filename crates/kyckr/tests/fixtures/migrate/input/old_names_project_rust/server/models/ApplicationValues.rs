#[allow(dead_code)]
pub struct ApplicationValues {
    #[Value({"path":"yon.database.port","type":"integer","default":5432,"min":1,"max":65535})]
    database: u16,
    #[Value("${yon.database.label:primary}")]
    label: String,
}

