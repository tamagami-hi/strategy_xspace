import { describe, expect, it } from 'vitest'
import type { Cause, Unknowns } from '../../src/api/types/unknowns'
import { NOT_DEFINED, causeText, causesLine, cellParts, partsText } from '../../src/format/causes'

const BROKERAGE: Cause = {
  part: 'brokerage',
  fills: 440,
  trades: 220,
  days: 51,
  first_day: '2026-07-23',
  last_day: '2026-11-01',
  no_plan_row: [{ plan: 'Basic Brokerage', instrument_kind: 'index_option', from: '2026-11-02' }],
}

const GST: Cause = { ...BROKERAGE, part: 'gst', no_plan_row: undefined, follows: 'brokerage' }

const UNKNOWN: Unknowns = { causes: [BROKERAGE, GST], metrics: { net_pnl: [0, 1], win_rate: [0, 1] } }

describe('a cause in words', () => {
  it('names the part, its fills, its days and why the plan left it unknown', () => {
    expect(causeText(BROKERAGE)).toBe(
      'Brokerage unknown on 440 fills over 51 days, 2026-07-23 to 2026-11-01: Basic Brokerage has no row in force for index options before 2026-11-02',
    )
  })

  it('names a plan with no row at all for the kind, and one day by its date', () => {
    const once: Cause = {
      ...BROKERAGE,
      fills: 2,
      days: 1,
      last_day: '2026-07-23',
      no_plan_row: [{ plan: 'Flat', instrument_kind: 'stock_future', from: null }],
    }
    expect(causeText(once)).toBe('Brokerage unknown on 2 fills on 2026-07-23: Flat has no row for stock futures')
    const option = { ...once, no_plan_row: [{ plan: 'Flat', instrument_kind: 'stock_option', from: null }] }
    expect(causeText(option)).toBe('Brokerage unknown on 2 fills on 2026-07-23: Flat has no row for stock options')
  })

  it('names a trade with no exit by its entry days and the engine reason in words', () => {
    const exit: Cause = {
      part: 'exit_price',
      trades: 1,
      days: 1,
      first_day: '2026-10-29',
      last_day: '2026-10-29',
      engine: ['run_ended_without_exit'],
    }
    expect(causeText(exit)).toBe(
      'Exit price unknown on 1 trade entered on 2026-10-29: the run ended with the position open',
    )
  })

  it('names a day with no gross by its days and every engine reason', () => {
    const gross: Cause = {
      part: 'gross_pnl',
      trades: 0,
      days: 2,
      first_day: '2026-11-03',
      last_day: '2026-11-04',
      engine: ['missing_session', 'no_session_price'],
    }
    expect(causeText(gross)).toBe(
      'Gross P&L unknown on 2 days, 2026-11-03 to 2026-11-04: a session missing while a position was held; no price for a held position at the close',
    )
  })

  it('gives a number its causes in one line, a part that follows another named with it', () => {
    expect(causesLine(UNKNOWN, 'net_pnl')).toBe(`${causeText(BROKERAGE)}; GST unknown with brokerage`)
  })

  it('says why a number with nothing missing is not defined for its sample, and stays quiet without causes read', () => {
    expect(causesLine(UNKNOWN, 'profit_factor')).toBe('no losing trade to divide by')
    expect(causesLine(UNKNOWN, 'some_later_figure')).toBe(NOT_DEFINED)
    expect(causesLine(undefined, 'net_pnl')).toBeNull()
  })

  it('names the parts a cell reads, and none it does not', () => {
    const parts = ['brokerage', 'gst', 'measured_slippage']
    expect(partsText(cellParts(parts, 'net'))).toBe('brokerage, GST')
    expect(partsText(cellParts(parts, 'slippage'))).toBe('measured slippage')
    expect(cellParts(parts, 'gross')).toEqual([])
    expect(partsText(cellParts(['exit_price', 'stt'], 'charges'))).toBe('exit price, STT')
  })
})
