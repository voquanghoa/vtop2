// Generates tests/fixtures/list.json: blessed 0.1.81's List (selection and
// scrolling) driven through random sequences of the operations vtop used.
// After every operation the fixture records `selected` and `childBase` (the
// first visible row). blessed: https://github.com/chjj/blessed, MIT.
//
// Usage: node list.js > ../../tests/fixtures/list.json
'use strict'

const { Writable, PassThrough } = require('stream')
const blessed = require('blessed')

const output = new Writable({ write (chunk, enc, cb) { cb() } })
Object.assign(output, { isTTY: true, columns: 80, rows: 60 })
const input = new PassThrough()
Object.assign(input, { isTTY: true, setRawMode () {} })
const screen = blessed.screen({ input, output, terminal: 'xterm-256color' })

let state = 1
const random = n => {
  state = (state * 1103515245 + 12345) % 2147483648
  return state % n
}

let unique = 0
const items = n => Array.from({ length: n }, () => `item ${unique++}`)

const sequences = []
for (let seq = 0; seq < 60; seq++) {
  const height = 1 + random(12)
  const list = blessed.list({ parent: screen, top: 0, left: 0, width: 20, height, keys: true, vi: true })
  const ops = []
  let count = random(40)
  list.setItems(items(count))
  ops.push({ op: 'setItems', count, keep: -1, selected: list.selected, base: list.childBase })
  for (let step = 0; step < 40; step++) {
    const kind = random(7)
    let op
    if (kind === 0) {
      list.up(); op = { op: 'up' }
    } else if (kind === 1) {
      list.down(); op = { op: 'down' }
    } else if (kind === 2) {
      const by = random(2 * height + 3) - height - 1
      list.move(by); op = { op: 'move', by }
    } else if (kind === 3) {
      const index = random(count + 3) - 1
      list.select(index); op = { op: 'select', index }
    } else {
      // setItems, as vtop's draw did. Sometimes the selected item's text
      // survives at a new position (blessed then follows it).
      const next = random(2) ? count : random(40)
      const fresh = items(next)
      let keep = -1
      if (next > 0 && count > 0 && random(2)) {
        keep = random(next)
        fresh[keep] = list.ritems[list.selected]
      }
      count = next
      list.setItems(fresh)
      op = { op: 'setItems', count, keep }
    }
    ops.push(Object.assign(op, { selected: list.selected, base: list.childBase }))
  }
  sequences.push({ height, ops })
  list.detach()
}

process.stdout.write('[\n' + sequences.map(s => JSON.stringify(s)).join(',\n') + '\n]\n')
process.exit(0)
