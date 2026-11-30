# The README demo. Record it from the repository root with a jef on PATH:
#
#   vhs docs/demo/demo.tape
#
# It writes docs/demo/demo.gif. The workspace comes from docs/demo/setup.sh.

Output docs/demo/demo.gif

Set Shell "bash"
Set FontSize 15
Set Width 1000
Set Height 620
Set Padding 20
Set Theme "Catppuccin Mocha"
Set TypingSpeed 45ms
Set WindowBar Colorful

Hide
Type "source docs/demo/setup.sh" Enter
Sleep 2s
Show

Type "# Where does everything stand?" Sleep 400ms Enter
Type "jef status" Sleep 400ms Enter
Sleep 3s

Type "clear" Enter
Type "# Which repositories have the awesome feature?" Sleep 400ms Enter
Type "jef find awesome" Sleep 400ms Enter
Sleep 3s

Type "clear" Enter
Type "# Switch to it everywhere it exists" Sleep 400ms Enter
Type "jef checkout awesome" Sleep 400ms Enter
Sleep 3s

Type "clear" Enter
Type "# Which branches were merged and forgotten?" Sleep 400ms Enter
Type "jef merged" Sleep 400ms Enter
Sleep 4s
