// Generates tests/fixtures/screen.json by running vtop 0.6.1's own app.js
// (installed from npm, otherwise unmodified) inside blessed with a fake
// terminal of a fixed size, then dumping every cell: character, colours, bold.
//
// The only changes made to app.js are vtop2's intentional differences
// (PLAN.md, "Intentional differences from vtop"): the header says "vtop2" and
// the footer links to the vtop2 repository.
//
// Everything that varies is pinned: hostname, load average, clock, sensor
// values (fed one per draw tick) and the process list.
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

// [name, cols, rows, theme, draw ticks]
const SCENARIOS = [
  ['80x24-parallax', 80, 24, 'parallax', 120],
  ['120x40-parallax', 120, 40, 'parallax', 300],
  ['100x30-wizard', 100, 30, 'wizard', 60],
  ['60x20-brew', 60, 20, 'brew', 40],
  ['45x16-dark', 45, 16, 'dark', 30],
  ...['acid', 'becca', 'certs', 'gooey', 'gruvbox', 'monokai', 'nord', 'seti'].map(theme => [`80x24-${theme}`, 80, 24, theme, 20])
]

function runOne ([name, cols, rows, theme, ticks]) {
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
    columns: ['Command', 'CPU %', 'Count', 'Memory %'],
    currentValue: PROCESSES.map(([c, p, n, m]) => ({ 'Command': c, 'CPU %': p, 'Count': n, 'Memory %': m })),
    poll () {}
  }

  const realLoad = Module._load
  Module._load = function (request, parent, isMain) {
    if (parent && parent.filename === appFile) {
      if (request === 'blessed') return fakeBlessed
      if (request === 'os') return Object.assign({}, require('os'), { hostname: () => HOSTNAME, loadavg: () => LOAD_AVERAGE })
      if (request === './upgrade.js') return { check () {}, install () {} }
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
  substitute("'{|}http://parall.ax/vtop'", "'{|}https://github.com/voquanghoa/vtop2'")

  process.argv = [process.argv[0], appFile, '--theme', theme, '--update-interval', String(UPDATE_INTERVAL)]
  const app = new Module(appFile, module)
  app.filename = appFile
  app.paths = Module._nodeModulePaths(vtopDir)
  app._compile(source, appFile)

  for (let tick = 1; tick <= ticks; tick++) {
    cpu.currentValue = cpuValues[tick - 1]
    memory.currentValue = memValues[tick - 1]
    advanceTo(tick * UPDATE_INTERVAL)
  }
  screen.render()

  // Each cell: [attr, char]; attr = flags << 18 | fg << 9 | bg, 0x1ff = default.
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
  const result = { name, cols, rows, theme, ticks, hostname: HOSTNAME, loadAverage: LOAD_AVERAGE, clock: CLOCK, cpu: cpuValues, memory: memValues, processes: PROCESSES, text, attrs }
  fs.writeSync(1, JSON.stringify(result))
  realExit(0)
}

if (process.argv[2] === '--one') {
  runOne(JSON.parse(process.argv[3]))
} else {
  const fixtures = SCENARIOS.map(s => execFileSync(process.execPath, [__filename, '--one', JSON.stringify(s)], { maxBuffer: 1 << 26 }).toString())
  process.stdout.write('[\n' + fixtures.join(',\n') + '\n]\n')
}
