import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

const SHEET = readFileSync(join(process.cwd(), 'src/styles/replayMeasure.module.css'), 'utf8')
const SEE_THROUGH = /^color-mix\(in srgb, var\(--color-(gain|loss)\) \d{1,2}%, transparent\)$/

function backgroundOf(selector: string) {
  const start = SHEET.indexOf(`${selector} {`)
  const rule = SHEET.slice(start, SHEET.indexOf('}', start))
  return /background:\s*([^;]+);/.exec(rule)?.[1].trim() ?? null
}

describe('the measure box over a chart', () => {
  it.each(['.box', ".box[data-rising='false']"])('%s fills with a tint the candles show through', (selector) => {
    expect(backgroundOf(selector)).toMatch(SEE_THROUGH)
  })
})
