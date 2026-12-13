import { describe, expect, it } from 'vitest'
import type { PlanRow } from '../../../src/api/types'
import type { SetupSpec } from '../../../src/api/types/runs'
import { chargesNothing, coverText, kindsTraded, nothingText, uncovered } from '../../../src/pages/runs/planCover'

function row(id: number, name: string, kind: string, from: string): PlanRow {
  return {
    id,
    name,
    instrument_kind: kind,
    per_order_paise: 2000,
    pct: null,
    pct_ppb: null,
    cap_paise: null,
    effective_from: from,
    source: 'broker',
    verified: false,
    verified_ts: null,
    note: '',
  }
}

const PLANS = [
  row(1, 'the late plan', 'index_option', '2026-10-22'),
  row(2, 'the flat plan', 'index_option', '2026-01-01'),
  row(3, 'the flat plan', 'index_future', '2026-11-01'),
  row(4, 'the late plan', 'index_option', '2026-11-05'),
]
const RANGE = { from: '2026-10-19', to: '2026-10-28' }

function spec(underlying: SetupSpec['underlying'], type: 'intraday' | 'positional', legs: string[]): SetupSpec {
  return {
    underlying,
    strategy_type: { type },
    legs: legs.map((leg) => ({ instrument: { type: leg as 'option' | 'future' | 'equity' } })),
    parameters: {},
    filters: { dte: null, weekdays: null, vix: null },
    slippage: { pct_of_premium: null },
  }
}

const NIFTY = { type: 'index' as const, name: 'NIFTY' }
const STOCK = { type: 'stock' as const, symbol: 'RELIANCE' }

describe('a plan against the range and what the strategy trades', () => {
  it('reads the kinds a strategy trades as the engine charges them', () => {
    expect(kindsTraded(spec(NIFTY, 'intraday', ['option', 'option', 'future']))).toEqual(['index_option', 'index_future'])
    expect(kindsTraded(spec(STOCK, 'intraday', ['future', 'equity']))).toEqual(['stock_future', 'equity_intraday'])
    expect(kindsTraded(spec(STOCK, 'intraday', ['option', 'future']))).toEqual(['stock_option', 'stock_future'])
    expect(kindsTraded(spec(STOCK, 'positional', ['equity']))).toEqual(['equity_delivery', 'equity_intraday'])
  })

  it('names a kind whose first row of the plan starts after the range starts, from that row', () => {
    expect(uncovered(PLANS, '1', ['index_option'], RANGE)).toEqual([{ kind: 'index_option', from: '2026-10-22' }])
    expect(uncovered(PLANS, '4', ['index_option'], RANGE)).toEqual([{ kind: 'index_option', from: '2026-10-22' }])
  })

  it('names a kind the plan has no row for', () => {
    expect(uncovered(PLANS, '2', ['index_option', 'index_future'], RANGE)).toEqual([{ kind: 'index_future', from: '2026-11-01' }])
    expect(uncovered(PLANS, '2', ['stock_future'], RANGE)).toEqual([{ kind: 'stock_future', from: null }])
  })

  it('names nothing for a covering plan, for none, or before the range is chosen', () => {
    expect(uncovered(PLANS, '2', ['index_option'], RANGE)).toEqual([])
    expect(uncovered(PLANS, '', ['index_option'], RANGE)).toEqual([])
    expect(uncovered(PLANS, '1', ['index_option'], null)).toEqual([])
  })

  it('names a kind whose row in force charges nothing, by its percentage or its cap of 0', () => {
    const plans = [
      { ...row(1, 'zero', 'index_option', '2026-01-01'), pct: '0.00', pct_ppb: 0, cap_paise: 0 },
      { ...row(2, 'capped', 'index_option', '2026-01-01'), pct: '0.03', pct_ppb: 300_000, cap_paise: 0 },
      { ...row(3, 'only a share', 'index_option', '2026-01-01'), per_order_paise: null, pct: '0.00', pct_ppb: 0 },
      { ...row(4, 'flat', 'index_option', '2026-01-01'), cap_paise: 0 },
      { ...row(5, 'lesser', 'index_option', '2026-01-01'), pct: '0.03', pct_ppb: 300_000, cap_paise: 2000 },
    ]
    const named = (id: string) => chargesNothing(plans, id, ['index_option'], RANGE)
    expect(named('1')).toEqual([{ kind: 'index_option', why: 'percentage' }])
    expect(named('2')).toEqual([{ kind: 'index_option', why: 'cap' }])
    expect(named('3')).toEqual([{ kind: 'index_option', why: 'percentage' }])
    expect(named('4')).toEqual([])
    expect(named('5')).toEqual([])
    expect(named('')).toEqual([])
    expect(chargesNothing(plans, '1', ['index_future'], RANGE)).toEqual([])
    expect(chargesNothing(plans, '1', ['index_option'], null)).toEqual([])
    expect(nothingText('Basic Brokerage', { kind: 'index_option', why: 'percentage' })).toBe(
      'Basic Brokerage charges ₹0.00 an order on index options: its percentage is 0',
    )
    expect(nothingText('Basic Brokerage', { kind: 'index_future', why: 'cap' })).toBe(
      'Basic Brokerage charges ₹0.00 an order on index futures: its cap is 0',
    )
  })

  it('reads only the rows in force in the range for that', () => {
    const zero = { pct: '0.00', pct_ppb: 0 }
    const plans = [
      { ...row(1, 'the plan', 'index_option', '2026-01-01'), ...zero },
      row(2, 'the plan', 'index_option', '2026-06-01'),
      { ...row(3, 'the plan', 'index_option', '2026-11-01'), ...zero },
    ]
    expect(chargesNothing(plans, '1', ['index_option'], RANGE)).toEqual([])
    expect(chargesNothing(plans, '1', ['index_option'], { from: '2026-10-19', to: '2026-11-23' })).toHaveLength(1)
    expect(chargesNothing(plans, '1', ['index_option'], { from: '2026-05-01', to: '2026-05-31' })).toHaveLength(1)
  })

  it('says which days or kinds read unknown and what to do', () => {
    expect(coverText('the late plan', [{ kind: 'index_option', from: '2026-10-22' }], RANGE)).toBe(
      'the late plan has no row in force for index options before 2026-10-22, so brokerage, GST and every net figure read unknown from 2026-10-19 to 2026-10-21. Choose a plan in force from 2026-10-19, or none (excl. brokerage).',
    )
    expect(
      coverText(
        'the flat plan',
        [
          { kind: 'index_future', from: '2026-11-01' },
          { kind: 'stock_future', from: null },
        ],
        RANGE,
      ),
    ).toBe(
      'the flat plan has no row in force for index futures in the range and no row for stock futures, so brokerage, GST and every net figure read unknown on their fills. Choose a plan in force from 2026-10-19, or none (excl. brokerage).',
    )
  })
})
