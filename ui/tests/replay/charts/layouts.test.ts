import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { LAYOUTS, WIDTHS, lookAt, panesOf, remember, remembered } from '../../../src/replay/charts/layouts'

const KEY = 'strategyspace.replay.charts'
const FIRST = { layout: 'one', looks: [] }

function kept(value: unknown) {
  localStorage.setItem(KEY, typeof value === 'string' ? value : JSON.stringify(value))
  return remembered()
}

describe('the layouts', () => {
  beforeEach(() => localStorage.clear())
  afterEach(() => vi.restoreAllMocks())

  it('are one to four charts, each with a name of its own', () => {
    expect(LAYOUTS.map(([name]) => panesOf(name))).toEqual([1, 2, 2, 3, 4])
    expect(new Set(LAYOUTS.map(([, label]) => label)).size).toBe(LAYOUTS.length)
  })

  it('offer one second to fifteen minutes', () => {
    expect(WIDTHS.map(([, text]) => text)).toEqual(['1s', '5s', '15s', '1m', '3m', '5m', '15m'])
  })

  it('look like one-minute candles until told otherwise', () => {
    expect(lookAt([], 0)).toEqual({ width: 60, style: 'candles' })
    expect(lookAt([{ width: 5, style: 'line' }], 0)).toEqual({ width: 5, style: 'line' })
    expect(lookAt([{ width: 5, style: 'line' }], 1)).toEqual({ width: 60, style: 'candles' })
  })

  it('are kept as they were left', () => {
    const left = { layout: 'four' as const, looks: [{ width: 300 as const, style: 'line' as const }] }
    remember(left)
    expect(remembered()).toEqual(left)
  })

  it('begin with one chart when nothing was kept', () => {
    expect(remembered()).toEqual(FIRST)
  })

  it.each([
    ['no JSON', 'not json'],
    ['a number', 7],
    ['nothing', 'null'],
    ['a list', []],
    ['a layout there is not', { layout: 'twelve', looks: [] }],
    ['looks that are no list', { layout: 'one', looks: 'all' }],
  ])('begin with one chart when %s was kept', (_, value) => {
    expect(kept(value)).toEqual(FIRST)
  })

  it('keep a layout whose looks cannot be read, and the looks whose layout cannot', () => {
    expect(kept({ layout: 'rows' })).toEqual({ layout: 'rows', looks: [] })
    expect(kept({ layout: 'twelve', looks: [{ width: 15, style: 'line' }] })).toEqual({ layout: 'one', looks: [{ width: 15, style: 'line' }] })
  })

  it.each([
    ['a timeframe there is not', { width: 7, style: 'candles' }],
    ['a style there is not', { width: 60, style: 'bars' }],
    ['nothing', null],
    ['a word', 'wide'],
  ])('take the first look in place of %s, so the others keep their charts', (_, look) => {
    expect(kept({ layout: 'two', looks: [look, { width: 15, style: 'line' }] }).looks).toEqual([
      { width: 60, style: 'candles' },
      { width: 15, style: 'line' },
    ])
  })

  it('keep Fit with its look, and read a look kept before Fit as one without it', () => {
    const fitted = { width: 60, style: 'candles', fit: true }
    expect(kept({ layout: 'columns', looks: [fitted, { width: 15, style: 'line' }] }).looks).toEqual([fitted, { width: 15, style: 'line' }])
    expect(lookAt([{ width: 15, style: 'line' }], 0).fit).toBeUndefined()
    expect(kept({ layout: 'one', looks: [{ width: 60, style: 'candles', fit: 'yes' }] }).looks).toEqual([{ width: 60, style: 'candles' }])
  })

  it('keep the ladder factor with its look, and drop a look whose factor is no number above 0 (UI-18)', () => {
    const raised = { width: 60, style: 'candles', indicators: ['ladder'], ladderFactor: 1.02 }
    expect(kept({ layout: 'one', looks: [raised] }).looks).toEqual([raised])
    for (const ladderFactor of [0, -1, '1.02', null]) {
      expect(kept({ layout: 'one', looks: [{ ...raised, ladderFactor }] }).looks).toEqual([{ width: 60, style: 'candles' }])
    }
  })

  it('keep the indicators chosen with a look, and drop a look naming one there is not', () => {
    const chosen = { width: 300, style: 'candles', indicators: ['ema9', 'rsi'] }
    expect(kept({ layout: 'one', looks: [chosen] }).looks).toEqual([chosen])
    expect(kept({ layout: 'one', looks: [{ ...chosen, indicators: ['macd'] }] }).looks).toEqual([{ width: 60, style: 'candles' }])
  })

  it('read a look kept with the old Lines box as one with Boxes and Levels only, every strategy line off', () => {
    const old = { width: 60, style: 'candles', layers: { boxes: false, levels: true, lines: true } }
    const [look] = kept({ layout: 'one', looks: [old] }).looks
    expect(look).toEqual({ width: 60, style: 'candles', layers: { boxes: false, levels: true } })
    expect(look.strategyLines).toBeUndefined()
  })

  it('keep the strategy lines turned on with a look, and drop a look whose strategy lines are not words', () => {
    const chosen = { width: 60, style: 'candles', strategyLines: ['["the spike","entry:0:0:right","ago(spot, 15m)"]'] }
    expect(kept({ layout: 'one', looks: [chosen] }).looks).toEqual([chosen])
    expect(kept({ layout: 'one', looks: [{ ...chosen, strategyLines: [7] }] }).looks).toEqual([{ width: 60, style: 'candles' }])
    expect(kept({ layout: 'one', looks: [{ ...chosen, strategyLines: 'all' }] }).looks).toEqual([{ width: 60, style: 'candles' }])
  })

  it('keep no more looks than there are charts', () => {
    const look = { width: 60, style: 'line' }
    expect(kept({ layout: 'four', looks: Array.from({ length: 9 }, () => look) }).looks).toHaveLength(4)
  })

  it('begin with one chart, and say nothing, where storage is blocked', () => {
    vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => {
      throw new Error('blocked')
    })
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('blocked')
    })
    expect(remembered()).toEqual(FIRST)
    expect(() => remember({ layout: 'four', looks: [] })).not.toThrow()
  })
})
