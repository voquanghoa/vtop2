// Generates tests/fixtures/process.json from vtop 0.6.1's process sensor.
//
// The parsing, grouping, rounding and sorting below are copied verbatim from
// vtop's sensors/process.js (https://github.com/MrRio/vtop, MIT,
// (c) 2014 James Hall, Parallax Agency Ltd). Only `ps` output, the platform
// and the core count were turned into parameters.
//
// Usage: node process.js > ../../tests/fixtures/process.json
'use strict'

function poll (stdout, platform, cores, sort) {
  const stats = {}
  const lines = stdout.split('\n')
  // Ditch the first line
  lines[0] = ''
  for (const line in lines) {
    const currentLine = lines[line].trim().replace('  ', ' ')
    const words = currentLine.split(' ')
    if (typeof words[0] !== 'undefined' && typeof words[1] !== 'undefined') {
      const cpu = words[0].replace(',', '.')
      const mem = words[1].replace(',', '.')
      const offset = cpu.length + mem.length + 2
      let comm = currentLine.slice(offset)
      // If we're on Mac then remove the path
      if (/^darwin/.test(platform)) {
        comm = comm.split('/')
        comm = comm[comm.length - 1]
      } else {
        // Otherwise assume linux and remove the unnecessary /1 info like
        // you get on kworker
        comm = comm.split('/')
        comm = comm[0]
      }
      // If already exists, then add them together
      if (typeof stats[comm] !== 'undefined') {
        stats[comm] = {
          cpu: parseFloat(stats[comm].cpu, 10) + parseFloat(cpu),
          mem: parseFloat(stats[comm].mem, 10) + parseFloat(mem),
          comm,
          count: parseInt(stats[comm].count, 10) + 1
        }
      } else {
        stats[comm] = {
          cpu,
          mem,
          comm,
          count: 1
        }
      }
    }
  }
  const statsArray = []
  for (const stat in stats) {
    // Divide by number of CPU cores
    const cpuRounded = parseFloat(stats[stat].cpu / cores).toFixed(1)
    const memRounded = parseFloat(stats[stat].mem).toFixed(1)
    statsArray.push({
      'Command': stats[stat].comm,
      'Count': stats[stat].count,
      'CPU %': cpuRounded,
      'Memory %': memRounded,
      'cpu': stats[stat].cpu,
      'mem': stats[stat].mem // exact cpu for comparison
    })
  }
  statsArray.sort((a, b) => parseFloat(b[sort]) - parseFloat(a[sort]))
  return statsArray
}

// Each process: [command as `ps -o comm` prints it, %cpu, %mem].
// Inputs avoid the parts of vtop's text parsing that vtop2 does not need
// (vtop2 reads processes through sysinfo instead of parsing `ps`).
const scenarios = [
  ['linux', 'linux', 4, [
    ['systemd', 0.0, 0.1], ['kthreadd', 0.0, 0.0], ['kworker/0:1', 0.4, 0.0],
    ['kworker/1:2', 0.2, 0.0], ['firefox', 35.5, 12.25], ['Web Content', 10.0, 3.75],
    ['Web Content', 12.5, 4.0], ['Web Content', 0.25, 1.25], ['bash', 0.0, 0.05],
    ['bash', 0.0, 0.05], ['Xorg', 3.0, 2.5], ['tie-a', 1.0, 0.5], ['tie-b', 1.0, 0.5]
  ]],
  ['darwin', 'darwin', 8, [
    ['/sbin/launchd', 0.1, 0.1], ['/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', 20.0, 5.5],
    ['/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Helper (Renderer).app/Contents/MacOS/Google Chrome Helper (Renderer)', 4.2, 1.1],
    ['/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Helper (Renderer).app/Contents/MacOS/Google Chrome Helper (Renderer)', 6.6, 2.2],
    ['/usr/libexec/logd', 0.6, 0.3], ['zsh', 0.0, 0.0], ['-zsh', 0.0, 0.0], ['/usr/bin/zsh', 0.0, 0.0],
    ['WindowServer', 12.0, 1.75], ['kernel_task', 2.0, 0.75]
  ]]
]

const fixtures = []
for (const [name, platform, cores, processes] of scenarios) {
  const stdout = '%CPU %MEM COMM\n' + processes.map(([comm, cpu, mem]) => `${cpu} ${mem} ${comm}`).join('\n') + '\n'
  for (const sort of ['cpu', 'mem']) {
    const rows = poll(stdout, platform, cores, sort).map(row => [row['Command'], row['CPU %'], row['Count'], row['Memory %']])
    fixtures.push({ name, platform, cores, sort, processes, rows })
  }
}

process.stdout.write('[\n' + fixtures.map(f => JSON.stringify(f)).join(',\n') + '\n]\n')
