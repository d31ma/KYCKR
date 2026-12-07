class ApplicationValues {
  @Setting("${yon.test.limit:5}")
  limitText;
  @Setting({"path":"yon.test.limit","type":"integer","default":5,"min":1,"max":100})
  limit;
  @Setting("${yon.test.missing:fallback}")
  missing;
}

