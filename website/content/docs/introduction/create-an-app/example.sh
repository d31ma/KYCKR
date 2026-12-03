# Answer the questions in a terminal:
yckr --kw init my-app

# Or give every answer as an option:
yckr --kw init my-app --realm both --tac ts --yon py,go --target web,ios --features sockets,http-client

# Install every missing tool without asking:
yckr --kw init my-app --tac rs --yes

# Grow the app later:
yckr --kw add language server java
yckr --kw add target android
yckr --kw add feature topics
