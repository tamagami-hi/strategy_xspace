import { describe, expect, it } from 'vitest'
import { chargeParts, slippageFacts } from '../../../src/results/costs/slippage'
import { NO_BASIS } from '../../../src/results/tileViews'
import { paise, straddle } from '../summary/made'

const METRICS = {
  gross_pnl: paise(10_000_000),
  slippage_measured: paise(400_000),
  slippage_pct: paise(1_100_000),
}

function values(extra: object, labels: string[] = []) {
  return slippageFacts(straddle({ ...METRICS, ...extra }, labels), NO_BASIS).map(({ value }) => value)
}

describe('slippage in three figures', () => {
  it('adds what was met at the fills to what the percentage charged, and shares it out', () => {
    const facts = slippageFacts(straddle(METRICS), NO_BASIS)
    expect(facts.map(({ label }) => label)).toEqual([
      'Slippage in all',
      'For an average trade',
      'Share of the profit before charges',
    ])
    expect(facts.map(({ value }) => value)).toEqual(['₹15,000.00', '₹267.86', '15.0%'])
    expect(facts[0].sample).toBe('₹4,000.00 met at the fills, ₹11,000.00 charged by the percentage')
  })

  it('speaks of legs in a run counted by leg', () => {
    const facts = slippageFacts(straddle({ ...METRICS, trades_counted: 'legs' }), NO_BASIS)
    expect(facts[1]).toMatchObject({
      label: 'For an average leg',
      sample: '56 legs',
      tip: 'All the slippage over the number of legs.',
    })
  })

  it('counts only what was met when no percentage is set, and says so', () => {
    const [all] = slippageFacts(straddle({ ...METRICS, slippage_pct: paise(null) }, ['slippage % not set']), NO_BASIS)
    expect(all.value).toBe('₹4,000.00')
    expect(all.sample).toBe('₹4,000.00 met at the fills, no percentage is set')
  })

  it('says what slippage below zero means, and says nothing of it otherwise', () => {
    const [gained] = slippageFacts(straddle({ ...METRICS, slippage_measured: paise(-1_200_000) }), NO_BASIS)
    expect(gained.value).toBe('-₹1,000.00')
    expect(gained.more).toEqual(['Below zero, so it added to the profit: the prices met were better than the prices seen'])
    expect(slippageFacts(straddle(METRICS), NO_BASIS)[0].more).toEqual([])
  })

  it('stays unknown when a part is unknown, never a part of the whole', () => {
    expect(values({ slippage_measured: paise(null) })).toEqual(['unknown', 'unknown', 'unknown'])
    expect(values({ slippage_pct: paise(null) })).toEqual(['unknown', 'unknown', 'unknown'])
  })

  it('says why its share is unknown when the profit before charges is, and nothing is missing in the slippage', () => {
    const cause = { part: 'exit_price', trades: 4, days: 1, first_day: '2026-10-29', last_day: '2026-10-29' }
    const basis = { ...NO_BASIS, unknown: { causes: [cause], metrics: { gross_pnl: [0] } } }
    const facts = slippageFacts(straddle({ ...METRICS, gross_pnl: paise(null) }), basis)
    expect(facts.map(({ more }) => more)).toEqual([[], [], ['Exit price unknown on 4 legs entered on 2026-10-29']])
  })

  it('has no share when there was no profit before charges', () => {
    expect(values({ gross_pnl: paise(-5_000) })[2]).toBe('none')
    expect(values({ gross_pnl: paise(null) })[2]).toBe('unknown')
  })
})

describe('the charges by part', () => {
  const charged = (value: object) => chargeParts(straddle({ charges_by_component: { value, n: 26, unit: 'paise' } }))

  it('lists the largest first with its share, and leaves out what cost nothing', () => {
    expect(charged({ gst: 2_000, stt: 6_000, stamp_duty: 0 })).toEqual([
      { part: 'stt', paise: 6_000, share: '75.0%' },
      { part: 'gst', paise: 2_000, share: '25.0%' },
    ])
  })

  it('names an unknown part first, and gives no share of a sum that is unknown', () => {
    expect(charged({ stt: 975, brokerage: null })).toEqual([
      { part: 'brokerage', paise: null, share: '' },
      { part: 'stt', paise: 975, share: '' },
    ])
  })
})
