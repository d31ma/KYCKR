yckr --kw bundle
ls dist/web/.tachyon/tac-client.js*
yckr --k serve --production --key-file <file>
yckr --kw start --backend <url> --key-file <file> --port 8080
curl -sI -H 'Accept-Encoding: br' http://127.0.0.1:8080/.tachyon/tac-client.js
