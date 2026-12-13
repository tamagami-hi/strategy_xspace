import { describe, expect, it } from 'vitest'
import { dayStatusText, isGap } from '../../src/format/dayStatus'

describe("a day's status", () => {
  it('names a day the run left out as unregistered by the reason the run kept, not as no data', () => {
    const day = {
      status: 'no_data',
      first_entry_ts: null,
      left_out: { status: 'unregistered', detail: 'the registry has no id for FUT:BFO:INFY:2026-11-26' },
    }
    expect(dayStatusText(day)).toBe('unregistered')
    expect(isGap(day)).toBe(true)
  })

  it('reads a day with no reason kept as its stored status', () => {
    expect(dayStatusText({ status: 'no_data', first_entry_ts: null })).toBe('no data')
    expect(dayStatusText({ status: 'no_data', first_entry_ts: null, left_out: null })).toBe('no data')
    expect(dayStatusText({ status: 'no_data', first_entry_ts: 1_793_245_560 })).toBe('data lost')
    expect(dayStatusText({ status: 'axis_untrusted', left_out: { status: 'axis_untrusted', detail: 'x' } })).toBe(
      'strike axis untrusted',
    )
  })
})
