import { describe, expect, it } from 'vitest'
import type { StockSplit } from '../../../src/api/types'
import type { SetupSpec } from '../../../src/api/types/runs'
import { splitNotes } from '../../../src/pages/runs/splitNotes'
import { CATALOGUE } from '../../builder/catalogue'
import { BONUS, withSplits } from './splitFixtures'

const RANGE = { from: '2026-10-19', to: '2026-10-30' }
const PUT_BACK =
  "Before its 1:1 bonus of 2026-10-28, RELIANCE's share prices on minute candles are put back as they traded; the days of the contract month it falls in are left out until then. A few other days can be left out too, where the prices do not show their scale; the result names each."

function version(leg: 'future' | 'equity', type: 'intraday' | 'btst' = 'intraday', reads_derivatives = false) {
  const spec = {
    underlying: { type: 'stock', symbol: 'RELIANCE' },
    strategy_type: { type },
    legs: [{ instrument: { type: leg } }],
  } as unknown as SetupSpec
  return { spec, reads_derivatives }
}

describe('what a range that meets a split puts back and leaves out', () => {
  it('says the prices are put back for a strategy that trades or reads futures or options', () => {
    const catalogue = withSplits([BONUS])
    expect(splitNotes(catalogue, version('future'), RANGE)).toEqual([PUT_BACK])
    expect(splitNotes(catalogue, version('equity', 'intraday', true), RANGE)).toEqual([PUT_BACK])
    expect(splitNotes(catalogue, version('future'), { ...RANGE, to: '2026-10-27' })).toEqual([PUT_BACK])
    expect(splitNotes(catalogue, version('future'), { from: '2026-11-20', to: '2026-11-30' })).toEqual([])
  })

  it('says that days in its first ten sessions can be left out too, where the range begins in them', () => {
    const catalogue = withSplits([BONUS])
    const watched =
      "In the first ten sessions from its 1:1 bonus of 2026-10-28, RELIANCE's share on minute candles is checked against its future; a day that still stands on the old prices, or on no known scale, is left out and the result names it."
    for (const from of ['2026-10-28', '2026-11-10']) {
      expect(splitNotes(catalogue, version('future'), { from, to: '2026-11-30' })).toEqual([watched])
    }
    expect(splitNotes(catalogue, version('equity'), { from: '2026-10-28', to: '2026-11-30' })).toEqual([])
    const later: StockSplit = { ...BONUS, id: 2, first_day: '2026-12-01' }
    const both = splitNotes(withSplits([BONUS, later]), version('future'), { from: '2026-11-02', to: '2026-12-31' })
    expect(both).toHaveLength(2)
    expect(both[1]).toBe(watched)
  })

  it('names every split ahead of the range in one sentence, a demerger as what it is', () => {
    const later: StockSplit = { ...BONUS, id: 2, kind: 'split', new_shares: 13_317, old_shares: 5_000, event: 'demerger', first_day: '2026-10-30' }
    expect(splitNotes(withSplits([BONUS, later]), version('future'), RANGE)).toEqual([
      "Before its 1:1 bonus of 2026-10-28 and its demerger of 2026-10-30, RELIANCE's share prices on minute candles are put back as they traded; the days of the contract months they fall in are left out until then. A few other days can be left out too, where the prices do not show their scale; the result names each.",
    ])
  })

  it('names only a position held over it for the shares alone, and nothing within the day', () => {
    const catalogue = withSplits([BONUS])
    expect(splitNotes(catalogue, version('equity'), RANGE)).toEqual([])
    const held = 'A position held over the 1:1 bonus of RELIANCE on 2026-10-28 is left out of every figure.'
    expect(splitNotes(catalogue, version('equity', 'btst'), RANGE)).toEqual([held])
    expect(splitNotes(catalogue, version('equity', 'btst'), { ...RANGE, to: '2026-10-27' })).toEqual([])
  })

  it('says a proposed one leaves nothing out yet, and nothing without a row', () => {
    const proposed = withSplits([{ ...BONUS, kind: null, confirmed: false }])
    const waiting = 'A split or bonus of RELIANCE on 2026-10-28 is proposed and not confirmed, so nothing is left out for it yet.'
    expect(splitNotes(proposed, version('future'), RANGE)).toEqual([waiting])
    expect(splitNotes(CATALOGUE, version('future'), RANGE)).toEqual([])
    expect(splitNotes(undefined, version('future'), RANGE)).toEqual([])
  })
})
