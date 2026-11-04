import { describe, expect, it } from 'vitest'
import type { BarRow, Gap, Instrument } from '../../src/api/types/replay'
import { barsShown, fieldOf, linePoint, seriesLine, splitAt, withBreaks } from '../../src/replay/chartData'
import { GAP_FROM, GAP_TO, SECOND, T0 } from './fixtures'

const GAPS: Gap[] = [[GAP_FROM, GAP_TO]]
const at = (ts: number, value: number | null = 25_000) => ({ ts, value })

function bar(minute: number, flags: Partial<BarRow> = {}): BarRow {
  return {
    ts: T0 + minute * 60 * SECOND,
    open_paise: 100,
    high_paise: 300,
    low_paise: 50,
    close_paise: 200,
    volume: 10,
    partial: false,
    gapped: false,
    ...flags,
  }
}

function instrument(key: string, kind: Instrument['kind']): Instrument {
  return {
    security_id: 1,
    key,
    kind,
    underlying: null,
    expiry: null,
    strike_paise: null,
    option_type: null,
    first_date: '2026-01-01',
    last_date: '2026-10-30',
  }
}

describe('withBreaks', () => {
  it('breaks the line across a gap with an absent point, never a value', () => {
    const line = withBreaks([at(GAP_FROM - SECOND), at(GAP_TO + SECOND)], GAPS)
    expect(line).toEqual([at(GAP_FROM - SECOND), at(GAP_FROM, null), at(GAP_TO + SECOND)])
  })

  it('leaves neighbouring seconds and thinned points with no gap between them alone', () => {
    const line = [at(T0), at(T0 + SECOND), at(T0 + 20 * SECOND)]
    expect(withBreaks(line, GAPS)).toEqual(line)
  })

  it('breaks from the last point drawn when the gap falls between two batches', () => {
    const line = withBreaks([at(GAP_TO + SECOND)], GAPS, GAP_FROM - SECOND)
    expect(line).toEqual([at(GAP_FROM, null), at(GAP_TO + SECOND)])
  })
})

describe('linePoint', () => {
  it('turns paise into rupees for the axis and keeps an absent price absent', () => {
    expect(linePoint(T0, 2_500_050)).toEqual({ ts: T0, value: 25_000.5 })
    expect(linePoint(T0, null)).toEqual({ ts: T0, value: null })
    expect(linePoint(T0, 0)).toEqual({ ts: T0, value: 0 })
  })
})

describe('seriesLine', () => {
  it('reads the asked field of each second and breaks at the gaps the reply and the grid name', () => {
    const reply = {
      rows: [
        { ts: T0, spot_price: 2_500_000 },
        { ts: T0 + SECOND, spot_price: null },
        { ts: GAP_TO + SECOND, spot_price: 2_500_100 },
      ],
      gaps: [],
    }
    expect(seriesLine(reply, 'spot_price', GAPS)).toEqual([
      at(T0),
      at(T0 + SECOND, null),
      at(T0 + 2 * SECOND, null),
      at(GAP_TO + SECOND, 25_001),
    ])
  })
})

describe('splitAt', () => {
  it('parts what has happened by a second from what has not', () => {
    const line = [at(T0), at(T0 + SECOND), at(T0 + 2 * SECOND)]
    expect(splitAt(line, T0 + SECOND)).toEqual([line.slice(0, 2), line.slice(2)])
    expect(splitAt(line, T0 - SECOND)).toEqual([[], line])
  })
})

describe('barsShown', () => {
  it('shows a bar only after its last second has passed', () => {
    const bars = [bar(0), bar(1), bar(2)]
    expect(barsShown(bars, '1m', T0 + 59 * SECOND)).toEqual([])
    expect(barsShown(bars, '1m', T0 + 60 * SECOND)).toEqual([bars[0]])
    expect(barsShown(bars, '1m', T0 + 179 * SECOND)).toEqual(bars.slice(0, 2))
  })

  it('counts a bar by its own timeframe', () => {
    const bars = [bar(0), bar(5)]
    expect(barsShown(bars, '5m', T0 + 299 * SECOND)).toEqual([])
    expect(barsShown(bars, '5m', T0 + 300 * SECOND)).toEqual([bars[0]])
  })
})

describe('fieldOf', () => {
  it("names the field each kind of security is read by, as the feed's fields do", () => {
    expect(fieldOf(instrument('IDX:NSE:NIFTY', 'IDX'))).toBe('spot_price')
    expect(fieldOf(instrument('IDX:NSE:INDIAVIX', 'IDX'))).toBe('vix')
    expect(fieldOf(instrument('OPT:NFO:NIFTY:2026-11-03:2420000:CE', 'OPT'))).toBe('ltp')
    expect(fieldOf(instrument('EQ:NSE:RELIANCE', 'EQ'))).toBe('ltp')
  })
})
