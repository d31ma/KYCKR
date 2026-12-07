class ApplicationValues {
  @Value("${yon.test.limit:5}")
  limitText;
  @Value({"path":"yon.test.limit","type":"integer","default":5,"min":1,"max":100})
  limit;
  @Value("${yon.test.missing:fallback}")
  missing;
}

