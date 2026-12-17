import { describe, expect, it } from 'vitest'
import type { CandleDay, MarketDay } from '../../src/api/types/replay'
import { dayText } from '../../src/replay/pickerDays'

const HELD: CandleDay = { date: '2024-03-28', spot: true, spot_unknown: null, chain: false, futures: false }
const NO_CASH: CandleDay = { date: '2024-04-01', spot: false, spot_unknown: 'no_cash_candle', chain: false, futures: true }
const SECONDS: MarketDay = { date: '2024-04-01', in_store: true, seconds: 22_460, expiry: null, schema_version: 2, axis_trusted: true }

describe("a stock's candle day in the picker (SRC-17)", () => {
  it('says the spot is unknown on a day with no cash candle, and why', () => {
    expect(dayText({ date: NO_CASH.date, seconds: null, candles: NO_CASH }, true, true)).toBe('2024-04-01 (minute candles, spot unknown: no cash candle that day)')
  })

  it('tells a day whose cash candles are not read yet from one with none, and names a refused file', () => {
    const unread: CandleDay = { ...HELD, spot: null, spot_unknown: 'unread' }
    const refused: CandleDay = { ...HELD, spot: null, spot_unknown: 'refused' }
    expect(dayText({ date: HELD.date, seconds: null, candles: unread }, true, true)).toBe('2024-03-28 (minute candles, spot unknown: its cash candles not read yet)')
    expect(dayText({ date: HELD.date, seconds: null, candles: refused }, true, true)).toBe('2024-03-28 (minute candles, spot unknown: its cash candle file refused)')
  })

  it('says nothing more of a day that holds its cash candle', () => {
    expect(dayText({ date: HELD.date, seconds: null, candles: HELD }, true, true)).toBe('2024-03-28 (minute candles)')
  })

  it('keeps the reason beside the seconds of a day both sources hold', () => {
    expect(dayText({ date: NO_CASH.date, seconds: SECONDS, candles: NO_CASH }, true, true)).toBe(
      '2024-04-01 (seconds; minute candles, spot unknown: no cash candle that day)',
    )
  })
})
