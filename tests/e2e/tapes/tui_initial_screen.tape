Output docs/media/tui_initial_screen.gif
Set Columns 100
Set Rows 30
Set Padding 16
Env HOME "/tmp/ephact-betamax-e2e-home"

Hide
Type "./target/debug/ephact"
Enter
Wait+Screen "press any key to continue"
AssertText "EPHACT"
AssertText "run workflows locally in containers"
AssertText "press any key to continue"
Sleep 2s

Type "x"
Wait+Screen "What would you like to run?"
AssertText "Run workflow"
AssertStyle 4 6 12 '{"fg":"#080b10","bg":"#ff9433","bold":true}'
AssertText "Run action"
AssertText "Settings"
AssertText "Up/Down/j/k: Move | Enter: Select | q: Quit"
Sleep 3s
