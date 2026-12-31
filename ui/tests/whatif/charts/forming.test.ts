import { describe, expect, it } from 'vitest'
import type { LiveChain } from '../../../src/api/types/live'
import type { Candle } from '../../../src/replay/charts/candles'
import type { ChartSource } from '../../../src/replay/charts/source'
import { type Finished, type Forming, barsOfNow, followsTheMarket, grownBy, stillForming } from '../../../src/whatif/charts/forming'
import { MINUTE, OPEN, closeOf } from '../madePicture'
import { EXPIRY, LISTED, chainOf, quoteAt, secondOf } from './heardChain'

const [LOW, HIGH] = LISTED
const DONE: Finished = { ts: closeOf(30), strike: null }
const DAY = { date: '2026-08-12', expiry: EXPIRY, opens: OPEN, closes: closeOf(375) }
const SPOT: ChartSource = { kind: 'spot' }

function heard(chains: readonly LiveChain[], source: ChartSource = SPOT, finished: Finished = DONE, held: readonly Forming[] = []) {
  return chains.reduce((before, chain) => grownBy(chain, { ...DAY, source })(before, finished), held)
}

function prices(forming: readonly Forming[]) {
  return forming.map(({ minute, candle: { open, high, low, close } }) => [(minute - OPEN) / MINUTE, open, high, low, close])
}

describe('the candle of the running minute', () => {
  it('is made of the prices heard in it: the first, the highest, the lowest and the newest', () => {
    const heardAt = [2, 3, 4, 59].map((second, at) => chainOf(secondOf(31, second), [10_000, 10_300, 9_900, 10_100][at]))
    const forming = heard(heardAt)
    expect(prices(forming)).toEqual([[31, 100, 103, 99, 101]])
    expect(forming[0].heard).toBe(secondOf(31, 59))
  })

  it.each<[ChartSource, number | null, number]>([
    [SPOT, null, 100],
    [{ kind: 'vix' }, null, 12.5],
    [{ kind: 'ce', strike: HIGH }, null, 91],
    [{ kind: 'pe', strike: HIGH }, null, 72],
    [{ kind: 'straddle', strike: LOW }, null, 160],
    [{ kind: 'atm_straddle' }, HIGH, 163],
  ])('of %o takes its own price from the live chain', (source, strike, price) => {
    expect(followsTheMarket(source)).toBe(true)
    expect(prices(heard([chainOf(secondOf(31, 5), 10_000)], source, { ...DONE, strike }))).toEqual([[31, price, price, price, price]])
  })

  it.each<ChartSource>([{ kind: 'atm_iv' }, { kind: 'ce_iv', strike: LOW }, { kind: 'pe_iv', strike: LOW }])('is not there for %o, which goes by the minute', (source) => {
    expect(followsTheMarket(source)).toBe(false)
    expect(heard([chainOf(secondOf(31, 5), 10_000)], source, { ...DONE, strike: LOW })).toEqual([])
  })

  it('counts the last second to the minute that ends with it, and the next one to the next', () => {
    const forming = heard([chainOf(closeOf(31), 10_000), chainOf(secondOf(32, 1), 10_200)])
    expect(prices(forming)).toEqual([[31, 100, 100, 100, 100], [32, 102, 102, 102, 102]])
  })

  it("stays when its minute is over until the market's own candle is there, whatever is heard meanwhile", () => {
    const both = heard([chainOf(secondOf(31, 58), 10_000), chainOf(secondOf(32, 1), 10_200)])
    expect(prices(stillForming(both, DONE))).toHaveLength(2)
    expect(prices(stillForming(both, { ts: closeOf(31), strike: null }))).toEqual([[32, 102, 102, 102, 102]])
    const quiet = chainOf(secondOf(32, 2), 10_000, { index_paise: null })
    expect(prices(heard([chainOf(secondOf(31, 58), 10_000), quiet]))).toEqual([[31, 100, 100, 100, 100]])
  })

  const at = secondOf(31, 20)
  const strikes = (ce: LiveChain['strikes'][number]['ce'], pe: LiveChain['strikes'][number]['pe']) => ({ strikes: [{ strike_paise: LOW, ce, pe }] })
  const straddle: ChartSource = { kind: 'straddle', strike: LOW }
  it.each<[string, ChartSource, LiveChain]>([
    ['no price of the chain is there yet', SPOT, chainOf(at, 10_000, { ts: null })],
    ['the chain stands for more than a minute', SPOT, chainOf(at, 10_000, { now_ts: at + MINUTE + 1 })],
    ['it is of another day', SPOT, chainOf(at + 24 * 60 * MINUTE, 10_000)],
    ['the index is not heard', SPOT, chainOf(at, 10_000, { index_paise: null })],
    ['India VIX is unknown', { kind: 'vix' }, chainOf(at, 10_000, { vix_x100: null })],
    ['it is of another expiry', straddle, chainOf(at, 10_000, { expiry: '2026-08-20' })],
    ['the strike is not followed', { kind: 'ce', strike: 2_600_000 }, chainOf(at, 10_000)],
    ['the option is not listed', straddle, chainOf(at, 10_000, strikes(quoteAt(at, 9_000), null))],
    ['one leg has no price', straddle, chainOf(at, 10_000, strikes(quoteAt(at, 9_000), quoteAt(at, null)))],
    ['one leg was last heard in the minute before', straddle, chainOf(at, 10_000, strikes(quoteAt(at, 9_000), quoteAt(at, 7_000, { heard_ts: secondOf(30, 59) })))],
  ])('is not there while %s', (_, source, chain) => {
    expect(heard([chain], source, { ts: OPEN - MINUTE, strike: null })).toEqual([])
    const running = heard([chainOf(secondOf(31, 5), 10_000)], source)
    expect(heard([chain], source, DONE, running)).toEqual([])
  })

  it('is not there before the open and after the close, and the last one waits for its own candle', () => {
    expect(heard([chainOf(OPEN, 10_000)], SPOT, { ts: OPEN - MINUTE, strike: null })).toEqual([])
    const ends = heard([chainOf(closeOf(375), 10_000), chainOf(closeOf(375) + 1_000, 10_300)], SPOT, { ts: closeOf(374), strike: null })
    expect(prices(ends)).toEqual([[375, 100, 100, 100, 100]])
  })

  it("of prices without a time, as in the recorder's file, takes them as they stand", () => {
    const chain = chainOf(at, 10_000, strikes(quoteAt(at, 9_000, { heard_ts: null }), quoteAt(at, 7_000, { heard_ts: null })))
    expect(prices(heard([chain], straddle))).toEqual([[31, 160, 160, 160, 160]])
  })

  it('is not there for a minute whose own candle has come already', () => {
    expect(heard([chainOf(secondOf(31, 59), 10_000)], SPOT, { ts: closeOf(31), strike: null })).toEqual([])
  })

  it('of the straddle at the money keeps the strike of the last finished minute, and begins anew with the next one', () => {
    const source: ChartSource = { kind: 'atm_straddle' }
    const moved = chainOf(secondOf(31, 9), 10_000, { at_the_money_paise: HIGH })
    const forming = heard([chainOf(secondOf(31, 5), 10_000), moved], source, { ts: closeOf(30), strike: LOW })
    expect(forming.map(({ strike }) => strike)).toEqual([LOW])
    expect(prices(forming)).toEqual([[31, 160, 160, 160, 160]])
    expect(stillForming(forming, { ts: closeOf(30), strike: HIGH })).toEqual([])
    expect(prices(heard([moved], source, { ts: closeOf(30), strike: HIGH }, forming))).toEqual([[31, 163, 163, 163, 163]])
    expect(heard([moved], source, { ts: closeOf(30), strike: null })).toEqual([])
    expect(stillForming(forming, { ts: closeOf(30), strike: null })).toEqual(forming)
  })
})

describe('the bars of now', () => {
  const forming = heard([chainOf(secondOf(31, 5), 9_800), chainOf(secondOf(32, 5), 10_500)])
  const last: Candle = { start: closeOf(30), open: 99, high: 104, low: 97, close: 101, seconds: 60 }

  it('are one for each minute where a bar is a minute', () => {
    const bars = barsOfNow(forming, { ...last, start: closeOf(29) }, { origin: OPEN, width: 60 })
    expect(bars.map(({ start, open, close }) => [start, open, close])).toEqual([[closeOf(30), 98, 98], [closeOf(31), 105, 105]])
  })

  it('go on with the finished minutes of the same bar where it is wider', () => {
    const bars = barsOfNow(forming, last, { origin: OPEN, width: 300 })
    expect(bars.map(({ start, open, high, low, close }) => [start, open, high, low, close])).toEqual([[closeOf(30), 99, 105, 97, 105]])
    const before = barsOfNow(forming, { ...last, start: closeOf(25) }, { origin: OPEN, width: 300 })
    expect(before.map(({ start, open, high, low, close }) => [start, open, high, low, close])).toEqual([[closeOf(30), 98, 105, 98, 105]])
  })
})
