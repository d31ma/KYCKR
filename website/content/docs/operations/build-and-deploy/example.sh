yckr --kw bundle --target all
yckr --kw preview --target web
yckr --kw preview --target macos
TAC_BUILD_JOBS=1 yckr --kw bundle
yckr --kw cache status
yckr --k cache status
yckr --kw bundle --target windows --arch arm64
yckr --kw bundle --target windows --arch x64
yckr --kw bundle --target macos --arch universal
yckr --kw bundle --target ios --device
yckr --kw bundle --target ios --release
