import { describe, expect, it } from 'vitest'
import { measured, measureLines, spanText } from '../../../src/replay/charts/measure'

describe('a measurement between two points of a chart', () => {
  it('gives the change, its percent of the first price, the bars and their time at the chart width', () => {
    const between = measured({ logical: 10, price: 200 }, { logical: 25, price: 210 }, 60)
    expect(between).toEqual({ change: 10, percent: 5, bars: 15, seconds: 900, rising: true })
  })

  it('counts a fall and a measurement drawn leftwards as positive bars and time', () => {
    const between = measured({ logical: 40, price: 250 }, { logical: 30.4, price: 240 }, 5)
    expect(between).toEqual({ change: -10, percent: -4, bars: 10, seconds: 50, rising: false })
  })

  it('leaves the percent unknown from a zero price', () => {
    expect(measured({ logical: 0, price: 0 }, { logical: 2, price: 3 }, 1).percent).toBeNull()
  })

  it('leaves the percent out on a P&L chart, and gives it the sign of the change from a price below zero', () => {
    const pnl = measured({ logical: 0, price: -200 }, { logical: 2, price: 100 }, 60, true)
    expect(measureLines(pnl)).toEqual(['+300.00', '2 bars, 2m'])
    expect(measureLines(measured({ logical: 0, price: -200 }, { logical: 2, price: 100 }, 60))[0]).toBe('+300.00 (+150.00%)')
  })

  it('says the change with its sign and percent, then the bars and their time', () => {
    expect(measureLines(measured({ logical: 0, price: 24_000 }, { logical: 75, price: 24_120.5 }, 60))).toEqual([
      '+120.50 (+0.50%)',
      '75 bars, 1h 15m',
    ])
    expect(measureLines(measured({ logical: 0, price: 200 }, { logical: 1, price: 190 }, 1))).toEqual([
      '-10.00 (-5.00%)',
      '1 bar, 1s',
    ])
    expect(measureLines(measured({ logical: 0, price: 0 }, { logical: 0, price: 5 }, 15))).toEqual(['+5.00', '0 bars, 0s'])
  })

  it('writes a span in seconds, minutes and hours, leaving out the parts that are nothing', () => {
    expect(spanText(0)).toBe('0s')
    expect(spanText(45)).toBe('45s')
    expect(spanText(90)).toBe('1m 30s')
    expect(spanText(900)).toBe('15m')
    expect(spanText(3_600)).toBe('1h')
    expect(spanText(3_900)).toBe('1h 05m')
    expect(spanText(22_500)).toBe('6h 15m')
  })
})
