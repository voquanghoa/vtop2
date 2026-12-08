// Generates tests/fixtures/colour.json from blessed 0.1.81's colors.convert,
// the function vtop's theme colours went through. blessed:
// https://github.com/chjj/blessed, MIT, (c) 2013-2015 Christopher Jeffrey.
//
// Usage: node colour.js > ../../tests/fixtures/colour.json
'use strict'

const fs = require('fs')
const path = require('path')
const colors = require('blessed/lib/colors')

const inputs = new Set()

// Every colour used by the bundled themes.
const themesDir = path.join(__dirname, '..', '..', 'themes')
const walk = o => Object.values(o).forEach(v => {
  if (typeof v === 'object') walk(v)
  else if (typeof v === 'string') inputs.add(v)
})
for (const file of fs.readdirSync(themesDir).sort()) {
  const theme = JSON.parse(fs.readFileSync(path.join(themesDir, file), 'utf8'))
  walk({ title: theme.title, chart: theme.chart, table: theme.table, footer: theme.footer })
}
inputs.delete('line')

// Names, spellings and malformed values.
for (const name of Object.keys(colors.colorNames)) inputs.add(name)
for (const s of ['light-blue', 'bright white', 'Red', 'purple', '', '#', '#abc', '#ABC', '#12', '#zzzzzz', '#12345g', '#1234567']) inputs.add(s)

// A grid over RGB space, every 17th value per channel (0, 17, …, 255).
const hex = n => n.toString(16).padStart(2, '0')
for (let r = 0; r < 256; r += 17) {
  for (let g = 0; g < 256; g += 17) {
    for (let b = 0; b < 256; b += 17) inputs.add(`#${hex(r)}${hex(g)}${hex(b)}`)
  }
}
// Every palette colour itself, and one step off it.
for (const [r, g, b] of colors.vcolors) {
  inputs.add(`#${hex(r)}${hex(g)}${hex(b)}`)
  inputs.add(`#${hex(Math.min(r + 1, 255))}${hex(g)}${hex(Math.max(b - 1, 0))}`)
}

// 511 (0x1ff) is blessed's "terminal default colour".
const fixtures = [...inputs].map(input => [input, colors.convert(input)])
process.stdout.write('[\n' + fixtures.map(f => JSON.stringify(f)).join(',\n') + '\n]\n')
