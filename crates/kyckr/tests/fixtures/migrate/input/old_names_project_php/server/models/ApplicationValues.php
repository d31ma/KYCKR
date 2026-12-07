<?php
class ApplicationValues {
    #[Value('${yon.server.port:8080}')]
    public int $port = 0;
    #[Value({"path":"yon.catalog.size","type":"integer","default":5,"min":1,"max":100})]
    public int $size = 0;
    #[Value('${yon.redis.url:redis://127.0.0.1:6379}')]
    public string $redis = '';
}

