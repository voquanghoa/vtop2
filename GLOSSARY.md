# vtop2

A graphical activity monitor for the terminal: a Rust rewrite that reproduces the look and behaviour of the original vtop.

## Language

### Screen

**Header**:
The top row showing the app name and hostname on the left, the Load Average in the middle and the wall-clock time on the right.

**CPU Chart**:
The upper panel plotting overall CPU usage over time: the upper-left one beside the Overview, or the full-width one when the Overview is hidden.
_Avoid_: CPU graph, graph1

**Overview**:
The upper-right panel describing the machine: its Uptime, CPU, total memory and swap, and how full each physical disk is.
_Avoid_: info panel, static panel, system panel

**Memory Chart**:
The lower-left panel plotting used memory as a share of total memory over time.
_Avoid_: graph2, RAM graph

**Process List**:
The lower-right panel listing Process Groups as a table.
_Avoid_: process table, task list

**Footer**:
The bottom row listing the key bindings on the left and the project URL, or the Update Notice, on the right.

**Panel**:
One of the four bordered areas between the Header and the Footer: the CPU Chart, the Overview, the Memory Chart and the Process List.
_Avoid_: box, window, pane

**Focused Panel**:
The one Panel that receives the keys that belong to a Panel. Keys that belong to no Panel, such as the Theme Picker's, work whichever Panel is focused.
_Avoid_: active panel, selected panel (selected is the Process Group's)

**Full Screen**:
A Panel filling the screen between the Header and the Footer, often with more to show than it has room for beside the others.
_Avoid_: maximized view, zoom (Zoom Level is the charts')

**Zoom Level**:
How many screen columns one sample occupies in one chart, from 1/8 (zoomed out) to 8 (zoomed in). Each chart has its own.
_Avoid_: graph scale

**Theme**:
A named colour scheme for the Header, charts, Process List and Footer.
_Avoid_: skin, colour scheme

**Theme Picker**:
A popup for switching to another bundled Theme while vtop2 runs, showing each one on the whole screen before it is kept or cancelled.
_Avoid_: theme menu, theme switcher

**About**:
A popup saying what the running vtop2 is: its version, description, author, license and website.
_Avoid_: info, splash screen, version dialog

### Measurement

**Sample**:
One reading of a metric, as a percentage from 0 to 100.
_Avoid_: data point, value

**Uptime**:
How long the machine has run since it last booted.
_Avoid_: running time (that could mean vtop2's own)

**Process Group**:
All running processes that share the same command name, shown as one row.
_Avoid_: process, app

**Group CPU %**:
The summed CPU usage of a Process Group as a share of the whole machine, where 100% means every core is fully busy.

**Sort Order**:
Which column orders the Process List (Command, CPU %, Count or Memory %) and in which direction.

### Actions

**Kill Group**:
Sending a terminate signal to every process in the selected Process Group.
_Avoid_: killall, kill process

**Find**:
Selecting the next Process Group whose name starts with a typed letter or digit.
_Avoid_: search, filter

**Process Details**:
A view of every process in the selected Process Group, from which the group can be killed.
_Avoid_: inspector, info

**Full Screen Process List**:
The Process List in Full Screen, with more columns and a Search.
_Avoid_: maximized view, zoom (Zoom Level is the charts')

**Full Screen Overview**:
The Overview in Full Screen, with more about the machine: its operating system, every temperature sensor, network interface and physical disk.
_Avoid_: maximized view, zoom (Zoom Level is the charts'), system info

**Search**:
Narrowing the Full Screen Process List to the Process Groups whose names fuzzily match what is typed. Unlike Find, it hides the rows that do not match.
_Avoid_: filter, find

**Pause**:
Freezing the Process List's rows while the charts keep updating.
_Avoid_: freeze, hold

### Updating

**Update Check**:
Asking, in the background and at most once a day, whether a Release newer than the running one exists.
_Avoid_: auto-update (nothing is installed without the user's consent)

**Update Notice**:
The highlighted message that takes the project URL's place in the Footer when a newer Release exists.
_Avoid_: banner, popup, notification

**Install Method**:
How a copy of vtop2 got onto the machine: Homebrew, `install.sh`, Nix, or by hand. It decides whether vtop2 can run the Update or can only tell the user what to run.
_Avoid_: install source

**Update Prompt**:
The question asked in the terminal after the user quits, offering to update, to be asked later, or to skip that Release.
_Avoid_: update dialog

**Update**:
Replacing the installed vtop2 with a newer Release by running the tool that installed it.
_Avoid_: self-update, upgrade

### Distribution

**Release**:
A published version of vtop2, identified by a version tag such as `v1.0.0`, with a prebuilt archive for each supported platform.
_Avoid_: build, package

**Changelog**:
The list at the top of a Release's notes of the pull requests merged since the previous Release, grouped by what kind of change each one is.
_Avoid_: release log, what's new

**Tap**:
The separate repository from which Homebrew installs vtop2, so users run `brew install voquanghoa/tap/vtop2`.
_Avoid_: formula repo, brew repo
