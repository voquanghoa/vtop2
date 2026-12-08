// Generates tests/fixtures/chart.json from vtop 0.6.1's drawChart.
//
// The body of drawChart below is copied verbatim from vtop's app.js
// (https://github.com/MrRio/vtop, MIT, (c) 2014 James Hall, Parallax Agency Ltd).
// Only the surrounding module state was turned into function parameters.
//
// Usage: cd tools/reference && npm install && node chart.js > ../../tests/fixtures/chart.json
'use strict'

const Canvas = require('drawille')

function drawChart (charts, chartKey, position, graphScale) {
  const chart = charts[chartKey]
  const c = chart.chart
  c.clear()

  if (!charts[chartKey].plugin.initialized) {
    return false
  }

  const dataPointsToKeep = 5000

  charts[chartKey].values[position] = charts[chartKey].plugin.currentValue

  const computeValue = input => chart.height - Math.floor(((chart.height + 1) / 100) * input) - 1

  if (position > dataPointsToKeep) {
    delete charts[chartKey].values[position - dataPointsToKeep]
  }

  for (const pos in charts[chartKey].values) {
    if (graphScale >= 1 || (graphScale < 1 && pos % (1 / graphScale) === 0)) {
      const p = parseInt(pos, 10) + (chart.width - charts[chartKey].values.length)
      // calculated x-value based on graphScale
      const x = (p * graphScale) + ((1 - graphScale) * chart.width)

      // draws top line of chart
      if (p > 1 && computeValue(charts[chartKey].values[pos - 1]) > 0) {
        c.set(x, computeValue(charts[chartKey].values[pos - 1]))
      }

      // fills all area underneath top line
      for (let y = computeValue(charts[chartKey].values[pos - 1]); y < chart.height; y++) {
        if (graphScale > 1 && p > 0 && y > 0) {
          const current = computeValue(charts[chartKey].values[pos - 1])
          const next = computeValue(charts[chartKey].values[pos])
          const diff = (next - current) / graphScale

          for (let i = 0; i < graphScale; i++) {
            c.set(x + i, y + (diff * i))
            for (let j = y + (diff * i); j < chart.height; j++) {
              c.set(x + i, j)
            }
          }
        } else if (graphScale <= 1) {
          c.set(x, y)
        }
      }
    }
  }

  // Add percentage to top right of the chart by splicing it into the braille data
  const textOutput = c.frame().split('\n')
  const percent = `   ${chart.plugin.currentValue}`
  textOutput[0] = `${textOutput[0].slice(0, textOutput[0].length - 4)}{white-fg}${percent.slice(-3)}%{/white-fg}`

  return textOutput.join('\n')
}

// Deterministic pseudo-random walk in 0..=100 (integers, like vtop's sensors).
function series (seed) {
  let state = seed
  let value = 50
  return () => {
    state = (state * 1103515245 + 12345) % 2147483648
    value += (state % 21) - 10
    value = Math.max(0, Math.min(100, value))
    return value
  }
}

const scales = [0.125, 0.25, 0.5, 1, 2, 4, 8]
// [name, canvas width px, canvas height px, ticks, first initialized tick, seed]
const scenarios = [
  ['short', 40, 16, 12, 1, 7],
  ['late-start', 40, 16, 30, 6, 11],
  ['wide', 154, 40, 400, 1, 3],
  ['pruned', 60, 24, 5012, 1, 5],
  ['tiny', 8, 4, 20, 1, 9],
  ['narrow', 6, 8, 10, 1, 13]
]

const fixtures = []
for (const [name, width, height, ticks, start, seed] of scenarios) {
  for (const scale of scales) {
    const next = series(seed)
    const plugin = { initialized: false, currentValue: 0 }
    const charts = [{ chart: new Canvas(width, height), values: [], plugin, width, height }]
    let output = false
    for (let position = 1; position <= ticks; position++) {
      if (position >= start) {
        plugin.initialized = true
        plugin.currentValue = next()
      }
      // Only render the last tick; earlier ticks just record values the way drawChart does.
      if (position === ticks) {
        output = drawChart(charts, 0, position, scale)
      } else if (plugin.initialized) {
        charts[0].values[position] = plugin.currentValue
        if (position > 5000) delete charts[0].values[position - 5000]
      }
    }
    // Recorded samples are contiguous, so store the first position plus the values.
    const keys = Object.keys(charts[0].values).map(k => parseInt(k, 10))
    const samples = { first: keys[0], values: keys.map(k => charts[0].values[k]) }
    fixtures.push({ name, width, height, scale, position: ticks, current: plugin.currentValue, samples, output })
  }
}

process.stdout.write('[\n' + fixtures.map(f => JSON.stringify(f)).join(',\n') + '\n]\n')
