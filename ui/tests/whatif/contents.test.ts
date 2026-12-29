import { describe, expect, it } from 'vitest'
import { pictureKey } from '../../src/whatif/charts/picture'
import { type Content, askedCharts, contentOf, contentOfKey, distanceWords, namedCharts, nextContent, sourceOf, whyNoSource } from '../../src/whatif/contents'

const FEBRUARY = { strikes: [1_410_000, 1_415_000, 1_420_000, 1_425_000, 1_430_000], atm: 1_420_000 }
const DECEMBER = { strikes: [2_590_000, 2_595_000, 2_600_000, 2_605_000, 2_610_000], atm: 2_605_000 }
const TWO_BELOW: Content = { kind: 'pe', steps: -2 }
const LOOK = { width: 60, style: 'candles' } as const

function listed(...contents: Content[]) {
  return contents.map((content, at) => ({ id: `c${at}`, content, look: LOOK }))
}

describe('what a chart of the page shows', () => {
  it('keeps a strike as its distance, which lands on the right strike of another day', () => {
    const chosen = contentOf({ kind: 'pe', strike: 1_410_000 }, FEBRUARY)
    expect(chosen).toEqual(TWO_BELOW)
    expect(sourceOf(TWO_BELOW, FEBRUARY)).toEqual({ kind: 'pe', strike: 1_410_000 })
    expect(sourceOf(TWO_BELOW, DECEMBER)).toEqual({ kind: 'pe', strike: 2_595_000 })
  })

  it('counts by the strikes listed, not by rupees', () => {
    const uneven = { strikes: [1_400_000, 1_410_000, 1_415_000, 1_420_000], atm: 1_420_000 }
    expect(sourceOf({ kind: 'ce_iv', steps: -3 }, uneven)).toEqual({ kind: 'ce_iv', strike: 1_400_000 })
  })

  it('says why a chart has no contract on this day, and never takes the nearest one', () => {
    const far: Content = { kind: 'ce', steps: 3 }
    expect(sourceOf(far, FEBRUARY)).toBeNull()
    expect(sourceOf({ kind: 'pe', steps: -3 }, FEBRUARY)).toBeNull()
    expect(whyNoSource(far, FEBRUARY)).toBe('This day lists no strike 3 above the money at the start.')
    expect(whyNoSource({ kind: 'pe', steps: -3 }, FEBRUARY)).toBe('This day lists no strike 3 below the money at the start.')
    expect(sourceOf(far, { ...FEBRUARY, atm: null })).toBeNull()
    expect(whyNoSource(far, { ...FEBRUARY, atm: null })).toBe('The index is unknown at the start, so no strike can be counted from it.')
    expect(whyNoSource(TWO_BELOW, FEBRUARY)).toBeNull()
    expect(whyNoSource({ kind: 'vix' }, { ...FEBRUARY, atm: null })).toBeNull()
  })

  it('takes nothing the page cannot draw: no strategy, no future, no strike off the list', () => {
    expect(contentOf({ kind: 'strategy_mtm' }, FEBRUARY)).toBeNull()
    expect(contentOf({ kind: 'candle_future', expiry: '2021-02-25' }, FEBRUARY)).toBeNull()
    expect(contentOf({ kind: 'pe', strike: 1_412_500 }, FEBRUARY)).toBeNull()
    expect(contentOf({ kind: 'atm_iv' }, FEBRUARY)).toEqual({ kind: 'atm_iv' })
  })

  it('tells a distance in words', () => {
    expect(distanceWords(0)).toBe('at the money at the start')
    expect(distanceWords(-1)).toBe('1 strike below the money at the start')
    expect(distanceWords(4)).toBe('4 strikes above the money at the start')
  })

  it('names every chart that has something to show on this day, each name once', () => {
    const charts = listed({ kind: 'spot' }, TWO_BELOW, { kind: 'ce', steps: 3 }, { kind: 'vix' }, { kind: 'spot' })
    expect(namedCharts(charts, 'NIFTY', FEBRUARY)).toEqual([
      { name: 'NIFTY spot', source: { kind: 'spot' } },
      { name: 'NIFTY 14,100 PE', source: { kind: 'pe', strike: 1_410_000 } },
      { name: 'India VIX', source: { kind: 'vix' } },
    ])
  })

  it('asks for the charts that are near alone, each contract once, and never for a volatility, which has no paths', () => {
    const charts = listed({ kind: 'atm_straddle' }, TWO_BELOW, { kind: 'vix' }, TWO_BELOW, { kind: 'ce', steps: 0 }, { kind: 'atm_iv' }, { kind: 'pe_iv', steps: 0 })
    expect(askedCharts(charts, new Set(['c0', 'c1', 'c2', 'c3', 'c5', 'c6']), FEBRUARY)).toEqual(['atm_straddle', 'pe:1410000'])
    expect(askedCharts(charts, new Set(['c4']), FEBRUARY)).toEqual(['ce:1420000'])
    expect(askedCharts(charts, new Set(), FEBRUARY)).toEqual([])
  })

  it.each([
    [{ kind: 'spot' }, 'spot'],
    [{ kind: 'pe', steps: -2 }, 'pe:1410000'],
    [{ kind: 'straddle', steps: 1 }, 'straddle:1425000'],
  ] as [Content, string][])('spells %j as the server does, %s, and reads it back', (content, key) => {
    const source = sourceOf(content, FEBRUARY)
    expect(source && pictureKey(source)).toBe(key)
    expect(contentOfKey(key, FEBRUARY)).toEqual(content)
  })

  it('makes no chart of a key it does not know or a strike the day does not list', () => {
    for (const key of ['futures_gap', 'straddle', 'iv:straddle:1420000', 'pe:1412500', 'pe:']) {
      expect(contentOfKey(key, FEBRUARY)).toBeNull()
    }
  })

  it('offers next what is not on the page yet, working outwards from the money', () => {
    expect(nextContent(listed({ kind: 'spot' }))).toEqual({ kind: 'atm_straddle' })
    expect(nextContent(listed({ kind: 'spot' }, { kind: 'atm_straddle' }, { kind: 'atm_iv' }))).toEqual({ kind: 'ce', steps: 0 })
    const round = listed({ kind: 'spot' }, { kind: 'atm_straddle' }, { kind: 'atm_iv' }, { kind: 'ce', steps: 0 }, { kind: 'pe', steps: 0 })
    expect(nextContent(round)).toEqual({ kind: 'ce', steps: 1 })
    expect(nextContent([...round, ...listed({ kind: 'ce', steps: 1 })])).toEqual({ kind: 'pe', steps: -1 })
  })
})
