yckr --kw init my-app --name "My App"
yckr --kw init my-app --realm both --tac ts --yon py --target web,ios --features sockets --yes
yckr --kw add language server go
yckr --kw add target android
yckr --kw add feature topics
yckr --kw preview
yckr --kw preview --host shop.localhost
yckr --kw bundle
yckr --kw bundle --target macos
yckr --kw bundle --target ios
yckr --kw bundle --native --target macos
yckr --kw bundle --target android --release
yckr --kw bundle --target ios --device
yckr --kw bundle --target windows --arch arm64
yckr --k serve --production --key-file <file>
yckr --kw start --backend <url> --key-file <file>
yckr --kw doctor
yckr --k doctor
yckr --kw doctor --release
yckr --kw test
yckr --k test
yckr --kw test --coverage
yckr --k test --coverage
yckr --kw types
yckr --kw api freeze
yckr --k handler invoke server/controllers/ItemsController.py --route /items --method GET
yckr --kw migrate check
yckr --kw migrate fix
yckr --kw migrate fix --write
yckr --kw cache status
yckr --k cache status
yckr --kw cache clean
yckr --k cache clean
