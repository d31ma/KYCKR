public sealed class AnnotatedValues {
    [Value("${yon.app.title:Untitled}")]
    public string title = "";
    [Value({"path":"yon.app.size","type":"integer","default":5,"min":1,"max":100})]
    public long size = 0;
    [Value("${yon.app.title:Untitled}")]
    public string configuredApplicationValuexxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx = "";
}

