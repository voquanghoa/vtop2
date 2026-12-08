# Kill Group signals the group's PIDs directly instead of running `killall`

vtop ran `killall "<name>"` through a shell. The name was interpolated into the command string, which allowed shell injection, and `killall` can match processes outside the displayed group. vtop2 sends SIGTERM to exactly the PIDs that make up the selected Process Group. The rest of the behaviour stays as it was: there is no confirmation, and failures such as permission denied are ignored silently.
