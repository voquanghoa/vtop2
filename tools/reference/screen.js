// Generates tests/fixtures/screen.json by running vtop 0.6.1's own app.js
// (installed from npm, otherwise unmodified) inside blessed with a fake
// terminal of a fixed size, then dumping every cell: character, colours, bold.
//
// The only changes made to app.js are vtop2's intentional differences
// (PLAN.md, "Intentional differences from vtop"): the header says "vtop2",
// the footer lists vtop2's keys and links to the vtop2 repository when the
// link fits, a resize lays out
// the Footer and load average again and keeps the Process List selection,
// and the themes are vtop2's own files (seti and certs have visible borders).
//
// Everything that varies is pinned: hostname, load average, clock, sensor
// values (fed one per draw tick) and the process list. Some scenarios also
// press keys, use the mouse or resize the terminal after a given draw tick.
//
// Usage: node screen.js > ../../tests/fixtures/screen.json
'use strict'

const fs = require('fs')
const path = require('path')
const Module = require('module')
const { execFileSync } = require('child_process')
const { Writable, PassThrough } = require('stream')

const HOSTNAME = 'vtop-host'
const LOAD_AVERAGE = [1.23, 0.98, 0.5]
const CLOCK = [13, 37, 42]
const UPDATE_INTERVAL = 300

// The process list as the process sensor returns it, sorted by CPU.
const PROCESSES = [
  ['Google Chrome Helper (Renderer)', '12.5', 31, '28.4'],
  ['WindowServer', '6.1', 1, '1.8'],
  ['kernel_task', '3.3', 1, '0.8'],
  ['claude', '0.5', 7, '8.1'],
  ['zsh', '0.1', 37, '0.3'],
  ['Finder', '0.0', 1, '0.5'],
  ['launchd', '0.0', 1, '0.1'],
  ['a-very-long-process-name-that-does-not-fit-anywhere', '0.0', 2, '0.0']
]

// After `m` vtop re-polled: fresh figures, sorted by memory. The CPU figures
// differ from PROCESSES, as they would in a real poll, so no row keeps its
// text (blessed's setItems would otherwise follow the old row's text).
const BY_MEMORY = [
  ['Google Chrome Helper (Renderer)', '11.9', 31, '28.4'],
  ['claude', '0.7', 7, '8.1'],
  ['WindowServer', '5.8', 1, '1.8'],
  ['kernel_task', '3.1', 1, '0.8'],
  ['Finder', '0.2', 1, '0.5'],
  ['zsh', '0.3', 37, '0.3'],
  ['launchd', '0.1', 1, '0.1'],
  ['a-very-long-process-name-that-does-not-fit-anywhere', '0.1', 2, '0.0']
]
const SORTED = { cpu: PROCESSES, mem: BY_MEMORY }

// Key names (as vtop2's tests spell them) and the bytes a terminal sends.
const KEYS = {
  up: '\x1b[A', down: '\x1b[B', right: '\x1b[C', left: '\x1b[D',
  'C-u': '\x15', 'C-d': '\x04', 'C-b': '\x02', 'C-f': '\x06'
}

// A deterministic walk in 0..=100, one value per draw tick.
function series (seed, length) {
  let state = seed
  let value = 50
  const out = []
  for (let i = 0; i < length; i++) {
    state = (state * 1103515245 + 12345) % 2147483648
    value = Math.max(0, Math.min(100, value + (state % 21) - 10))
    out.push(value)
  }
  return out
}

// [name, cols, rows, theme, draw ticks, steps]. Each step happens right after
// draw tick `tick`: `keys` presses vtop's keys (vtop2's tests press the
// equivalent vtop2 keys: j/k → ↓/↑, g/G → Home/End, h/l → +/-, c/m → [/]), `mouse` sends a wheel or click at a
// 0-based cell, `resize` changes the terminal size.
const SCENARIOS = [
  ['80x24-parallax', 80, 24, 'parallax', 120],
  ['120x40-parallax', 120, 40, 'parallax', 300],
  ['100x30-wizard', 100, 30, 'wizard', 60],
  ['60x20-brew', 60, 20, 'brew', 40],
  ['45x16-dark', 45, 16, 'dark', 30],
  ...['acid', 'becca', 'certs', 'gooey', 'gruvbox', 'monokai', 'nord', 'seti'].map(theme => [`80x24-${theme}`, 80, 24, theme, 20]),
  ['keys-navigation', 80, 30, 'parallax', 20, [
    { tick: 3, keys: ['j', 'j', 'j', 'down'] },
    { tick: 5, keys: ['k', 'G'] },
    { tick: 7, keys: ['g', 'C-d'] },
    { tick: 9, keys: ['C-f', 'up'] },
    { tick: 12, keys: ['C-b', 'j', 'j', 'm'] }
  ]],
  // Fewer processes than rows: paging clamps to the items.
  ['keys-short-list', 60, 40, 'nord', 20, [
    { tick: 2, keys: ['G'] },
    // Not Ctrl+U: blessed names it `u`, and vtop's `u` started a self-upgrade.
    { tick: 4, keys: ['C-b', 'up'] },
    { tick: 6, keys: ['C-f', 'k', 'k'] },
    { tick: 8, keys: ['g', 'C-f'] },
    { tick: 10, keys: ['C-d'] },
    { tick: 12, keys: ['m'] },
    { tick: 14, keys: ['j', 'j', 'j', 'j', 'j'] }
  ]],
  ['keys-zoom', 100, 30, 'wizard', 120, [
    { tick: 40, keys: ['h', 'h'] },
    { tick: 80, keys: ['left', 'h', 'h'] },
    { tick: 100, keys: ['l', 'right'] },
    { tick: 110, keys: ['j', 'j'] }
  ]],
  ['keys-zoom-out', 100, 30, 'gruvbox', 200, [
    { tick: 150, keys: ['l', 'l', 'l', 'l', 'l'] }
  ]],
  ['keys-sort', 80, 30, 'monokai', 20, [
    { tick: 3, keys: ['j', 'j', 'j', 'c'] },
    { tick: 6, keys: ['j', 'j', 'm'] },
    { tick: 10, keys: ['j', 'm'] },
    { tick: 14, keys: ['c'] },
    { tick: 17, keys: ['j', 'j'] }
  ]],
  ['mouse', 100, 30, 'parallax', 20, [
    { tick: 3, mouse: { kind: 'wheeldown', x: 70, y: 20 } },
    { tick: 4, mouse: { kind: 'wheeldown', x: 70, y: 20 } },
    { tick: 5, mouse: { kind: 'wheelup', x: 70, y: 20 } },
    { tick: 6, mouse: { kind: 'wheeldown', x: 20, y: 20 } },
    { tick: 8, mouse: { kind: 'click', x: 60, y: 21 } }
  ]],
  ['resize-smaller', 120, 40, 'parallax', 40, [
    { tick: 10, keys: ['j', 'j', 'j', 'j', 'j', 'j'] },
    { tick: 20, resize: [80, 24] }
  ]],
  ['resize-larger', 60, 20, 'seti', 40, [
    { tick: 10, keys: ['G'] },
    { tick: 20, resize: [100, 34] }
  ]]
]

function runOne ([name, cols, rows, theme, ticks, steps = []]) {
  const start = { cols, rows }
  const realExit = process.exit
  process.exit = () => {}
  process.env.TERM = 'xterm-256color'

  // Virtual timers, so time only moves when we say so.
  let now = 0
  let nextId = 1
  const timers = new Map()
  global.setTimeout = (fn, ms = 0, ...args) => { const id = nextId++; timers.set(id, { fn, args, at: now + ms, every: 0 }); return id }
  global.setInterval = (fn, ms = 0, ...args) => { const id = nextId++; timers.set(id, { fn, args, at: now + ms, every: Math.max(ms, 1) }); return id }
  global.clearTimeout = global.clearInterval = id => timers.delete(id)
  global.setImmediate = (fn, ...args) => global.setTimeout(fn, 0, ...args)
  const advanceTo = t => {
    for (;;) {
      let next = null
      for (const [id, timer] of timers) if (timer.at <= t && (!next || timer.at < next[1].at)) next = [id, timer]
      if (!next) break
      const [id, timer] = next
      now = timer.at
      if (timer.every) timer.at += timer.every
      else timers.delete(id)
      timer.fn(...timer.args)
    }
    now = t
  }

  const RealDate = Date
  global.Date = class extends RealDate {
    constructor (...args) {
      if (args.length) super(...args)
      else super(2026, 11, 8, ...CLOCK)
    }
  }

  // A terminal that is `cols` x `rows` and throws its output away.
  const output = new Writable({ write (chunk, enc, cb) { cb() } })
  Object.assign(output, { isTTY: true, columns: cols, rows })
  const input = new PassThrough()
  Object.assign(input, { isTTY: true, setRawMode () {} })

  const vtopDir = path.dirname(require.resolve('vtop/package.json'))
  const appFile = path.join(vtopDir, 'app.js')
  const blessed = require('blessed')
  let screen = null
  const fakeBlessed = Object.assign({}, blessed, {
    program: options => blessed.program(Object.assign({}, options, { input, output, terminal: 'xterm-256color' })),
    screen: options => (screen = blessed.screen(Object.assign({}, options, { input, output, terminal: 'xterm-256color' })))
  })

  const cpuValues = series(7, ticks)
  const memValues = series(13, ticks)
  const cpu = { title: 'CPU Usage', type: 'chart', interval: 200, initialized: true, currentValue: 0, poll () {} }
  const memory = { title: 'Memory Usage', type: 'chart', interval: 200, initialized: true, currentValue: 0, poll () {} }
  const processPlugin = {
    title: 'Process List',
    type: 'table',
    interval: 2000,
    initialized: true,
    sort: 'cpu',
    columns: [],
    currentValue: [],
    // vtop2 marks the sorted column's header with an arrow.
    poll () {
      const cpu = processPlugin.sort === 'cpu' ? 'CPU % ▼' : 'CPU %'
      const mem = processPlugin.sort === 'mem' ? 'Memory % ▼' : 'Memory %'
      processPlugin.columns = ['Command', cpu, 'Count', mem]
      processPlugin.currentValue = SORTED[processPlugin.sort].map(([c, p, n, m]) => ({ 'Command': c, [cpu]: p, 'Count': n, [mem]: m }))
    }
  }
  processPlugin.poll()

  const realLoad = Module._load
  Module._load = function (request, parent, isMain) {
    if (parent && parent.filename === appFile) {
      if (request === 'blessed') return fakeBlessed
      if (request === 'os') return Object.assign({}, require('os'), { hostname: () => HOSTNAME, loadavg: () => LOAD_AVERAGE })
      if (request === './upgrade.js') return { check () {}, install () {} }
      if (request === 'child_process') return { exec () {} }
      const theme = /^\.\/themes\/([a-z]+)\.json$/.exec(request)
      if (theme) return JSON.parse(fs.readFileSync(path.join(__dirname, '../../themes', `${theme[1]}.json`), 'utf8'))
      if (request === './sensors/cpu.js') return cpu
      if (request === './sensors/memory.js') return memory
      if (request === './sensors/process.js') return processPlugin
    }
    return realLoad.apply(this, arguments)
  }

  let source = fs.readFileSync(appFile, 'utf8')
  const substitute = (from, to) => {
    if (!source.includes(from)) throw new Error(`app.js no longer contains ${from}`)
    source = source.split(from).join(to)
  }
  substitute('{bold}vtop{/bold}', '{bold}vtop2{/bold}')
  substitute('` vtop for ${os.hostname()}', '` vtop2 for ${os.hostname()}')
  // The URL only when it fits after the keys (blessed aligns it right only
  // when three columns are left over), laid out again on resize.
  substitute("    text += '{|}http://parall.ax/vtop'\n", '')
  substitute('    footerRight.setContent(text)', `    const vtop2Url = 'https://github.com/voquanghoa/vtop2'
    const vtop2Footer = () => footerRight.setContent(
      blessed.helpers.stripTags(text).length + 3 + vtop2Url.length <= screen.width ? text + '{|}' + vtop2Url : text)
    vtop2Footer()
    screen.on('resize', vtop2Footer)`)
  // vtop2's own keys, those of the Process List as the Focused Panel
  // (docs/adr/0009-own-key-bindings.md, 0013-keys-act-on-the-focused-panel.md).
  substitute(`      'dd': 'Kill process',
      'j': 'Down',
      'k': 'Up',
      'g': 'Jump to top',
      'G': 'Jump to bottom',
      'c': 'Sort by CPU',
      'm': 'Sort by Mem'`, `      '⌫⌫': 'Kill',
      '←↕→': 'Move',
      'Enter': 'Info',
      '[]': 'Sort',
      '|': 'Pause',
      '\\\\': 'Theme',
      '?': 'Help',
      '.': 'About'`)
  // Resizing: the Footer stays at the bottom, the load average centred, and
  // the new Process List keeps the selection.
  substitute('top: program.rows - 1,', "top: '100%-1',")
  substitute('left: Math.floor(program.cols / 2 - (28 / 2))', "left: '50%-14'")
  substitute(`        if (graph2appended) {
          screen.remove(graph2)`, `        const keptSelection = graph2appended ? processListSelection.selected : 0
        if (graph2appended) {
          screen.remove(graph2)`)
  substitute(`        processList.append(processListSelection)
        processListSelection.focus()`, `        processList.append(processListSelection)
        processListSelection.setItems(currentItems)
        processListSelection.select(keptSelection)
        processListSelection.focus()`)

  // vtop2's maximize icon on the Process List's top border, drawn after
  // the list and its label.
  substitute("        processList.setLabel(` ${charts[2].plugin.title} `)", `        processList.setLabel(\` \${charts[2].plugin.title} \`)
        if (screen.vtop2Icon) screen.remove(screen.vtop2Icon)
        screen.vtop2Icon = blessed.box({
          top: processList.atop,
          left: processList.aleft + processList.width - 5,
          width: 3,
          height: 1,
          content: '[□]'
        })
        screen.append(screen.vtop2Icon)`)

  process.argv = [process.argv[0], appFile, '--theme', theme, '--update-interval', String(UPDATE_INTERVAL)]
  const app = new Module(appFile, module)
  app.filename = appFile
  app.paths = Module._nodeModulePaths(vtopDir)
  app._compile(source, appFile)

  // The screen after the draw tick that follows each step, and at the end.
  // Each cell: [attr, char]; attr = flags << 18 | fg << 9 | bg, 0x1ff = default.
  const snapshots = []
  const snapshot = tick => {
    screen.render()
    const text = []
    const attrs = []
    for (let y = 0; y < rows; y++) {
      const line = screen.lines[y]
      text.push(line.map(cell => cell[1]).join(''))
      const runs = []
      for (const [attr] of line) {
        if (runs.length && runs[runs.length - 1][0] === attr) runs[runs.length - 1][1]++
        else runs.push([attr, 1])
      }
      attrs.push(runs)
    }
    snapshots.push({ tick, cols, rows, text, attrs })
  }

  const send = text => input.emit('data', Buffer.from(text))
  for (let tick = 1; tick <= ticks; tick++) {
    cpu.currentValue = cpuValues[tick - 1]
    memory.currentValue = memValues[tick - 1]
    advanceTo(tick * UPDATE_INTERVAL)
    if (tick === ticks || steps.some(s => s.tick === tick - 1)) snapshot(tick)
    for (const step of steps.filter(s => s.tick === tick)) {
      for (const key of step.keys || []) send(KEYS[key] || key)
      if (step.mouse) {
        const { kind, x, y } = step.mouse
        const at = `${x + 1};${y + 1}`
        if (kind === 'wheeldown') send(`\x1b[<65;${at}M`)
        if (kind === 'wheelup') send(`\x1b[<64;${at}M`)
        // blessed reads one mouse report per chunk of input.
        if (kind === 'click') { send(`\x1b[<0;${at}M`); send(`\x1b[<0;${at}m`) }
      }
      if (step.resize) {
        [cols, rows] = step.resize
        Object.assign(output, { columns: cols, rows })
        output.emit('resize')
      }
    }
  }
  const result = { name, cols: start.cols, rows: start.rows, theme, ticks, steps, hostname: HOSTNAME, loadAverage: LOAD_AVERAGE, clock: CLOCK, cpu: cpuValues, memory: memValues, processes: PROCESSES, byMemory: BY_MEMORY, snapshots }
  fs.writeSync(1, JSON.stringify(result))
  realExit(0)
}

if (process.argv[2] === '--one') {
  runOne(JSON.parse(process.argv[3]))
} else {
  const fixtures = SCENARIOS.map(s => execFileSync(process.execPath, [__filename, '--one', JSON.stringify(s)], { maxBuffer: 1 << 26 }).toString())
  process.stdout.write('[\n' + fixtures.join(',\n') + '\n]\n')
}
