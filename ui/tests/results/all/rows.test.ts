import { describe, expect, it } from 'vitest'
import type { AnalysisItem } from '../../../src/api/types/analyses'
import { type FigureGroup, countOf, figureGroups, found, nothingToShow } from '../../../src/results/all/rows'
import { metricOf } from '../../../src/results/Tiles'
import { NO_BASIS } from '../../../src/results/tileViews'
import { straddle } from '../summary/made'
import { item } from '../suite'

type Items = Record<string, AnalysisItem>

const ITEMS = {
  'scorecard.sharpe': item(1.4483, { unit: 'annualised', ci: [-1.21, 3.94] }),
  'scorecard.max_drawdown': item(1_231_711),
  'bootstrap.net_pnl': item(5_453_213, { ci: [-100_000, 9_000_000] }),
  'montecarlo.days.final_pnl': item(5_400_000, { method: 'whole days drawn again' }),
  'exits.stop_in_sample': item(null, { params: { reason: 'no trade could be swept' } }),
  'filters.gap_size': item(0, { unit: 'positions', params: { reason: 'no day has 20 earlier ones' } }),
  'tail.return_on_margin': item(null, { needs: "every held day's margin" }),
} as unknown as Items

function groups(metrics = straddle(), items: Items = ITEMS) {
  return figureGroups(metrics, NO_BASIS, items)
}

function rowOf(all: FigureGroup[], name: string) {
  return all.flatMap((group) => group.rows).find((row) => row.name === name)
}

function namesOf(all: FigureGroup[]) {
  return all.flatMap((group) => group.rows.map((row) => row.name))
}

describe('every figure of a run, in one list', () => {
  it("puts the analysis's likely range on the engine's own row, and lists the figure once", () => {
    const all = groups()
    expect(rowOf(all, 'Sharpe ratio')).toMatchObject({ value: '1.45', counted: '141 days' })
    expect(rowOf(all, 'Sharpe ratio')?.range).toBe('-1.21 to 3.94')
    expect(rowOf(all, 'Net profit')?.range).toBe('-₹1,000 to ₹90,000')
    expect(namesOf(all).filter((name) => name === 'Biggest fall')).toHaveLength(1)
    expect(namesOf(all).filter((name) => name === 'Net profit')).toHaveLength(1)
  })

  it('gives a range with one known bound, and why there is none where there is none', () => {
    const open = item(1.4, { unit: 'annualised', params: { bounds: [-1.21, null] } })
    const short = item(1.4, { unit: 'annualised', params: { reason: 'fewer than 11 days: 5' } })
    const needs = item(null, { needs: 'capital' })
    const rangeWith = (items: object) => rowOf(groups(straddle(), items as unknown as Items), 'Sharpe ratio')?.range
    expect(rangeWith({ 'scorecard.sharpe': open })).toBe('-1.21 to no limit')
    expect(rangeWith({ 'scorecard.sharpe': short })).toBe('fewer than 11 days: 5')
    expect(rangeWith({ 'scorecard.sharpe': needs })).toBe('needs capital')
    expect(rangeWith({ 'scorecard.sharpe': short, 'bootstrap.sharpe': open })).toBe('-1.21 to no limit')
    expect(rangeWith({ 'scorecard.sharpe': item(1.4) })).toBe('')
  })

  it('gives the five deepest falls by their size alone, and says where their dates are', () => {
    const fall = (depth: number) => ({ depth, start: '2026-10-23', trough: '2026-10-28', recovery: '2026-11-09', trading_days: 8 })
    const falls = { value: [3078332, 1136574, 788102, 725806, 268006].map(fall), n: 78, unit: 'paise' }
    const row = rowOf(groups(straddle({ drawdowns_top5: falls })), 'Five deepest falls')
    expect(row?.value).toBe('₹30,783.32; ₹11,365.74; ₹7,881.02; ₹7,258.06; ₹2,680.06')
    expect(row?.how).toContain('How far it fell, under Risk and confidence')
  })

  it("lists the analysis's own figures under their group, each with how it was worked out", () => {
    const own = groups().find((group) => group.rows.some((row) => row.key === 'montecarlo.days.final_pnl'))
    expect(own?.title).toBe('How far it could be luck')
    expect(own?.rows[0]).toMatchObject({ value: '₹54,000.00', counted: '141', how: 'whole days drawn again' })
  })

  it("lists no second likely range of net profit for an older report's simulated profit", () => {
    const ranged = item(5_400_000, { ci: [-500_000, 11_000_000] })
    const items = { ...ITEMS, 'montecarlo.days.final_pnl': ranged, 'montecarlo.resampled.final_pnl': ranged }
    const all = groups(straddle(), items as unknown as Items)
    expect(rowOf(all, 'Net profit')?.range).toBe('-₹1,000 to ₹90,000')
    expect(rowOf(all, 'Final profit, days drawn again')).toMatchObject({ value: '₹54,000.00', range: '' })
    expect(rowOf(all, 'Final profit, trades drawn again')).toMatchObject({ value: '₹54,000.00', range: '' })
  })

  it('puts a figure of the analysis in the group of the engine with the same name, never in a second one', () => {
    const luck = item(0.03, { unit: 'p-value' })
    const all = groups(straddle(), { ...ITEMS, 'permutation.p_value': luck } as unknown as Items)
    const titles = all.map((group) => group.title)
    expect(new Set(titles).size).toBe(titles.length)
    const [group] = all.filter(({ title }) => title === 'Is it more than luck?')
    expect(group.rows.at(0)?.key).toBe('psr_0')
    expect(group.rows.at(-1)?.name).toBe('Chance that luck alone does this well')
  })

  it('leaves out what only repeats another figure', () => {
    const repeated = ['expectancy_day', 'omega_0', 'streak_win_days', 'streak_loss_days', 'pnl_by_week', 'pnl_by_month']
    const keys = groups().flatMap((group) => group.rows.map((row) => row.key))
    expect(keys.filter((key) => repeated.includes(key))).toEqual([])
    expect(new Set(keys).size).toBe(keys.length)
  })

  it("lists the worst day once, and no second range of the biggest fall beside an older report's", () => {
    const items = {
      ...ITEMS,
      'tail.worst_day': item(-725_200, { method: 'the kept day of the lowest net P&L' }),
      'bootstrap.max_drawdown': item(1_231_711, { ci: [1_800_000, 9_400_000] }),
      'montecarlo.days.max_drawdown': item(1_000_000, { ci: [700_000, 3_100_000] }),
    } as unknown as Items
    const all = groups(straddle(), items)
    expect(namesOf(all).filter((name) => name === 'Worst day')).toHaveLength(1)
    expect(rowOf(all, 'Biggest fall')?.range).toBe('')
    expect(rowOf(all, 'Biggest fall, days drawn again')?.range).toBe('₹7,000.00 to ₹31,000.00')
    const { 'montecarlo.days.max_drawdown': _, ...older } = items
    expect(rowOf(groups(straddle(), older), 'Biggest fall')?.range).toBe('₹18,000 to ₹94,000')
    const why = nothingToShow({ 'tail.worst_day': item(null, { params: { reason: 'days of unknown P&L: 1 of 9' } }) } as unknown as Items)
    expect(why).toEqual([])
  })

  it('shows the profit per lot only when a trade is more than one lot', () => {
    const average = metricOf(straddle(), 'expectancy_trade')?.value as number
    const oneLot = straddle({ net_pnl_per_lot: { value: average, n: 56, unit: 'paise' } })
    const twoLots = straddle({ net_pnl_per_lot: { value: average / 2, n: 112, unit: 'paise' } })
    expect(namesOf(groups(oneLot))).not.toContain('Net profit per lot')
    expect(namesOf(groups(twoLots))).toContain('Net profit per lot')
  })

  it('keeps the profit per lot when it and the average trade are unknown, or not given', () => {
    const none = { value: null, n: 56, unit: 'paise' }
    const unknown = groups(straddle({ net_pnl_per_lot: none, expectancy_trade: none }))
    expect(rowOf(unknown, 'Net profit per lot')?.value).toBe('unknown')
    const older = groups(straddle({ net_pnl_per_lot: undefined, expectancy_trade: undefined }))
    expect(rowOf(older, 'Net profit per lot')?.value).toBe('not computed yet')
  })

  it('says why each analysis with no answer has none, and keeps it out of the list', () => {
    expect(nothingToShow(ITEMS).map(({ key, why }) => [key, why])).toEqual([
      ['filters.gap_size', 'no day has 20 earlier ones'],
      ['exits.stop_in_sample', 'no trade could be swept'],
      ['tail.return_on_margin', "needs every held day's margin"],
    ])
    const keys = groups().flatMap((group) => group.rows.map((row) => row.key))
    expect(keys).not.toContain('exits.stop_in_sample')
    expect(keys).not.toContain('filters.gap_size')
  })

  it('finds by every word asked, in the name, the group or how it is worked out', () => {
    expect(namesOf(found(groups(), 'sharpe (LO)'))).toEqual([
      'Sharpe ratio, allowing for linked days (Lo)',
      'Error of the daily Sharpe ratio (Lo)',
    ])
    expect(namesOf(found(groups(), 'drawn again'))).toContain('Final profit, days drawn again')
    expect(countOf(found(groups(), 'no such figure'))).toBe(0)
    expect(countOf(found(groups(), '  '))).toBe(countOf(groups()))
  })
})
