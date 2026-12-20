# TUT demo. Run from the repository root:
#
#   cargo build --release
#   vhs demos/tut-demo.tape
#   gif2webp -q 80 -m 6 demos/tut-demo.gif -o docs/images/tut-reader.webp
#
# Commit the tape and the WebP, not the GIF.

Output demos/tut-demo.gif

Set Shell "bash"
Set FontSize 22
Set Width 1100
Set Height 660
Set Padding 20
Set Theme "Catppuccin Mocha"
Set TypingSpeed 40ms
Set WindowBar Colorful

Hide
Type "export PATH=$PWD/target/release:$PATH; clear" Enter
Sleep 500ms
Show

Type "tut docs/PROJECT.md" Enter
Sleep 1500ms
Space
Sleep 900ms
Space
Sleep 900ms
Type "b"
Sleep 900ms
Type "5j"
Sleep 900ms
Type "/terminal"
Sleep 400ms
Enter
Sleep 1500ms
Type "n"
Sleep 900ms
Type "n"
Sleep 900ms
Type "N"
Sleep 900ms
Escape
Sleep 600ms
Type "G"
Sleep 1200ms
Type "g"
Sleep 1200ms
Type "q"
Sleep 500ms
