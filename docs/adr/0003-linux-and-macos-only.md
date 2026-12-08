# Support Linux and macOS only

vtop2 targets Linux and macOS only. The original vtop worked on Windows only through a partial fallback, and supporting Windows would add a third code path for signals, process names and terminal behaviour, which no user has asked for. Windows support can be added later, but no code should assume it exists.
